#!/usr/bin/env python3
"""Liga a ISO ou um disco em uma máquina virtual e manda nela. Usado pelos testes.

  vm.py ligar PASTA [--iso X] [--disco X]... [--bios] [--seguro] [--mem 4096] [--sem-rede] [--hora-local] [--ordem-da-placa]
  vm.py foto PASTA arquivo.png
  vm.py tecla PASTA meta_l-e ret ...        combinações com "-"
  vm.py digitar PASTA "texto"               no teclado ABNT2, ou no americano com TECLADO=us
  vm.py clicar PASTA X Y [LARGURA ALTURA]   com VEZES=2, dois cliques seguidos
  vm.py rolar PASTA 5                       a rodinha do mouse, para baixo (ou -5, para cima), onde o ponteiro estiver
  vm.py rodar PASTA "comando" [segundos]    pela porta serial, com a conta de teste do pendrive (ou CONTA=nome:senha)
  vm.py rede PASTA on|off                   tira ou devolve o cabo de rede, com a máquina ligada
  vm.py desligar PASTA

A pasta guarda os soquetes, a memória da UEFI e o texto da porta serial. Com --seguro, o Secure Boot vem ligado com as
chaves da Microsoft. Com --ordem-da-placa, liga pelo que o sistema
instalado escreveu na UEFI, e não pela ordem dos discos. A porta serial só tem conta se a ISO foi montada com EXTRA_KERNEL="console=ttyS0 console=tty0".
"""
import json
import os
import re
import secrets
import stat
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path


MARCADOR = ".windos-test-vm"


def caminho_qemu(path):
    path = Path(path).absolute()
    if any(c in str(path) for c in ",\n\r"):
        raise ValueError("Caminho incompatível com os parâmetros do QEMU")
    return path


def imagem(path):
    path = caminho_qemu(path)
    if path.is_symlink() or not path.is_file():
        raise ValueError("Use apenas imagens de disco em arquivos regulares, nunca um disco físico")
    return caminho_qemu(path.resolve())


def pasta_teste(pasta, criar=False):
    pasta = caminho_qemu(pasta)
    if pasta.is_symlink() or pasta.resolve() == Path("/"):
        raise ValueError("Pasta de teste inválida")
    if criar and not pasta.exists():
        pasta.mkdir(mode=0o700, parents=True)
    if not pasta.is_dir() or pasta.stat().st_uid != os.getuid():
        raise ValueError("A pasta de teste deve pertencer à conta local")
    marcador = pasta / MARCADOR
    if criar and not any(pasta.iterdir()):
        marcador.write_text("Wind OS test VM\n")
    if marcador.is_symlink() or not marcador.is_file() or marcador.read_text() != "Wind OS test VM\n":
        raise ValueError("Use uma pasta vazia ou criada anteriormente pelo vm.py")
    if pasta.stat().st_mode & 0o022 or any(p.is_symlink() for p in pasta.iterdir()):
        raise ValueError("Pasta de teste compartilhada ou com links simbólicos")
    for nome in ("uefi", "som.wav", "serial.txt", "pid"):
        alvo = pasta / nome
        if alvo.exists() and not alvo.is_file():
            raise ValueError("Arquivo de estado inválido: " + nome)
    for nome in ("qmp", "serial"):
        alvo = pasta / nome
        if alvo.exists() and not stat.S_ISSOCK(alvo.stat().st_mode):
            raise ValueError("Soquete inválido: " + nome)
    return pasta


class Qmp:
    def __init__(self, pasta):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(10)
        self.s.connect(str(pasta / "qmp"))
        self.f = self.s.makefile("rw")
        self.f.readline()
        self("qmp_capabilities")

    def __call__(self, comando, **argumentos):
        self.f.write(json.dumps({"execute": comando, "arguments": argumentos}) + "\n")
        self.f.flush()
        while True:
            r = json.loads(self.f.readline())
            if "return" in r:
                return r["return"]
            if "error" in r:
                sys.exit(r["error"]["desc"])


def ligar(pasta, args):
    pasta = pasta_teste(pasta, criar=True)
    if (pasta / "qmp").exists() or (pasta / "serial").exists():
        raise ValueError("A máquina já pode estar ligada; use outra pasta ou desligue-a")
    op = {"--mem": "4096"}
    discos, i = [], 0
    while i < len(args):
        if args[i] in ("--bios", "--seguro", "--sem-rede", "--hora-local", "--ordem-da-placa"):
            op[args[i]] = True
            i += 1
        elif args[i] in ("--disco", "--iso", "--mem") and i + 1 < len(args):
            if args[i] == "--disco":
                discos.append(str(imagem(args[i + 1])))
            op[args[i]] = str(imagem(args[i + 1])) if args[i] == "--iso" else args[i + 1]
            i += 2
        else:
            raise ValueError("Opção inválida: " + args[i])
    kvm = os.access("/dev/kvm", os.W_OK)
    c = ["qemu-system-x86_64", "-machine", "q35,smm=on" if op.get("--seguro") else "q35", "-smp", str(min(4, os.cpu_count())),
         "-m", op["--mem"], *(["-enable-kvm", "-cpu", "host"] if kvm else ["-accel", "tcg,thread=multi,tb-size=1024", "-cpu", os.environ.get("CPU", "Nehalem")]),
         "-device", "virtio-vga,xres={},yres={}".format(*os.environ.get("TELA", "1280x800").split("x")), "-display", "none", "-device", "virtio-tablet", "-device", "virtio-keyboard",
         "-audiodev", f"wav,id=som,path={pasta}/som.wav", "-device", "intel-hda", "-device", "hda-duplex,audiodev=som",
         "-qmp", f"unix:{pasta}/qmp,server,nowait", "-chardev", f"socket,id=ser,path={pasta}/serial,server=on,wait=off,logfile={pasta}/serial.txt", "-serial", "chardev:ser",
         "-device", "virtio-rng-pci", "-pidfile", f"{pasta}/pid", "-daemonize"]
    c += ["-nic", "none"] if op.get("--sem-rede") else ["-nic", "user,model=virtio-net-pci"]
    if not op.get("--bios"):
        base = Path("/usr/share/OVMF")
        seguro = bool(op.get("--seguro"))
        codigo = base / ("OVMF_CODE_4M.ms.fd" if seguro else "OVMF_CODE_4M.fd")
        if not (pasta / "uefi").exists():
            shutil.copy(base / ("OVMF_VARS_4M.ms.fd" if seguro else "OVMF_VARS_4M.fd"), pasta / "uefi")
        if seguro:
            c += ["-global", "driver=cfi.pflash01,property=secure,value=on"]
        c += ["-drive", f"if=pflash,format=raw,readonly=on,file={codigo}", "-drive", f"if=pflash,format=raw,file={pasta}/uefi"]
    if op.get("--hora-local"):
        # O relógio da placa como o Windows deixa: na hora de Brasília, e não na universal.
        agora = time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(time.time() - 3 * 3600))
        c += ["-rtc", f"base={agora}"]
    # A ISO entra como pendrive, que é como ela vai ser usada.
    if "--iso" in op:
        c += ["-drive", f"if=none,id=iso,format=raw,readonly=on,file={op['--iso']}", "-device", "qemu-xhci",
              "-device", "usb-storage,drive=iso,bootindex=0,removable=on"]
    for n, d in enumerate(discos):
        formato = "qcow2" if d.endswith(".qcow2") else "raw"
        c += ["-drive", f"if=none,id=d{n},format={formato},file={d},cache=writeback,discard=unmap", "-device", f"nvme,drive=d{n},serial=disco{n}" + ("" if op.get("--ordem-da-placa") else f",bootindex={n + 1}")]
    subprocess.run(c, check=True)
    print("ligada", "com KVM" if kvm else "sem KVM (bem mais lenta)")


def tecla(q, combinacao):
    q("send-key", keys=[{"type": "qcode", "data": t} for t in combinacao.split("-")])
    time.sleep(0.08)


NOMES = {" ": "spc", "\n": "ret", ".": "dot", ",": "comma", "-": "minus", "=": "equal", ";": "slash", ":": "shift-slash", "/": "ro", "|": "shift-backslash", "@": "shift-2", "&": "shift-7", ">": "shift-dot", "_": "shift-minus"}


if os.environ.get("TECLADO") == "us":
    NOMES |= {";": "semicolon", ":": "shift-semicolon", "/": "slash", "|": "shift-backslash"}


def digitar(q, texto):
    for ch in texto:
        n = NOMES.get(ch, ch.lower())
        tecla(q, f"shift-{n}" if ch.isupper() else n)


def rodar(pasta, comando, limite):
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(1)
    s.connect(str(pasta / "serial"))
    lido = ""

    def ate(padrao, limite):
        nonlocal lido
        fim = time.time() + limite
        while time.time() < fim:
            m = re.search(padrao, lido, re.S)
            if m:
                return m
            try:
                bloco = s.recv(65536)
                if not bloco:
                    raise ConnectionError("A porta serial foi fechada")
                lido += bloco.decode(errors="replace")
            except TimeoutError:
                pass
        return None

    s.sendall(b"\n")
    m = ate(r"login: $|[$#] $", 20)
    if not m:
        sys.exit("Nenhum prompt da VM foi encontrado")
    if "login" in m[0]:
        conta, _, senha = os.environ.get("CONTA", "windos:").partition(":")
        s.sendall(conta.encode() + b"\n")
        lido = ""
        if senha and ate(r"(?i)(password|senha): *$", 20):
            s.sendall(senha.encode() + b"\n")
            lido = ""
        if not ate(r"[$#] $", 60):
            sys.exit("A VM não confirmou o login")
    lido = ""
    marcador = "wind-fim-" + secrets.token_hex(12)
    s.sendall(f" stty -echo cols 250; PS1='$ '; {{ {comando}\n }} 2>&1; echo \"{marcador}:$?:\"\n".encode())
    m = ate(r"(?s)(.*)" + marcador + r":(\d+):", limite)
    if not m:
        print(lido)
        sys.exit("não terminou a tempo")
    saida = re.sub(r"\x1b\[[?0-9;]*[a-zA-Z]|\r", "", m[1])
    print(re.sub(r"^.*?stty -echo.*?\n(> )?", "", saida, count=1, flags=re.S).strip())
    return int(m[2])


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    acao, pasta, args = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
    if acao == "ligar":
        return ligar(pasta, args)
    pasta = pasta_teste(pasta)
    if acao == "rodar":
        sys.exit(rodar(pasta, args[0], float(args[1]) if len(args) > 1 else 60))
    q = Qmp(pasta)
    if acao == "foto":
        q("screendump", filename=os.path.abspath(args[0]), format="png")
    elif acao == "tecla":
        for t in args:
            tecla(q, t)
    elif acao == "digitar":
        digitar(q, args[0])
    elif acao == "rolar":
        for _ in range(abs(int(args[0]))):
            for d in (True, False) * int(os.environ.get("VEZES", 1)):
                q("input-send-event", events=[{"type": "btn", "data": {"button": "wheel-down" if int(args[0]) > 0 else "wheel-up", "down": d}}])
            time.sleep(0.05)
    elif acao == "clicar":
        x, y = int(args[0]), int(args[1])
        w, h = (int(args[2]), int(args[3])) if len(args) > 3 else tuple(int(n) for n in os.environ.get("TELA", "1280x800").split("x"))
        q("input-send-event", events=[{"type": "abs", "data": {"axis": "x", "value": x * 32767 // w}},
                                      {"type": "abs", "data": {"axis": "y", "value": y * 32767 // h}}])
        time.sleep(0.2)
        for d in (True, False) * int(os.environ.get("VEZES", 1)):
            q("input-send-event", events=[{"type": "btn", "data": {"down": d, "button": "left"}}])
            time.sleep(0.1)
    elif acao == "rede":
        nome = re.search(r"^(\S+?): .*type=nic", q("human-monitor-command", **{"command-line": "info network"}), re.M)[1]
        q("set_link", name=nome, up=args[0] == "on")
    elif acao == "desligar":
        q("quit")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
