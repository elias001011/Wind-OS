"""Põe um sistema novo no lugar do que está no disco, sem mexer nos arquivos da pessoa.

O novo é montado ao lado do antigo, na mesma partição, e só entra no lugar dele no fim, em uma troca única: se algo falhar
antes, o computador continua como estava. O antigo não é apagado: vira uma cópia, e dá para voltar a ele pelo menu de ligar.

Ficam: a pasta pessoal (é outra parte do disco e nem é aberta aqui), as contas e senhas, as redes, o idioma, os discos do
fstab e os aplicativos do Flathub. Os outros aplicativos vão para uma lista, e o sistema novo os instala quando houver internet.
Não ficam: mudanças feitas à mão em /etc e /usr/local, e fontes de programas de fora. São a causa mais comum do defeito.
"""
import json
import os
import re
import shutil
import subprocess
from datetime import datetime
from pathlib import Path

PACOTE = re.compile(r"[a-z0-9][a-z0-9+.-]{1,80}(:i386)?")
CAMADAS = Path("/run/live/rootfs")
PENDRIVE = Path("/run/live/medium/live")
GRUBS = Path("/usr/share/windos/instalador/pacotes")
PRECISA = 8_000_000_000

# Do sistema antigo para o novo, como estão.
LEVAR = """etc/hostname etc/hosts etc/machine-id etc/locale.conf etc/default/locale etc/default/keyboard etc/localtime etc/timezone
etc/adjtime etc/fstab etc/crypttab etc/NetworkManager/system-connections etc/windos etc/cups/printers.conf etc/cups/ppd
etc/bluetooth/main.conf etc/systemd/system/greetd.service.d/zz-entrar-direto.conf var/lib/bluetooth var/lib/systemd/backlight var/lib/systemd/rfkill
var/lib/AccountsService var/lib/flatpak
var/lib/windos/recuperacao""".split()


def camadas():
    return [CAMADAS / f"{n}.squashfs" for n in ("2-wind", "1-sistema")]


def instalados(raiz):
    """Os pacotes instalados, e quais vieram só por causa de outro."""
    todos, autos = set(), set()
    try:
        blocos = (raiz / "var/lib/dpkg/status").read_text(errors="replace").split("\n\n")
    except OSError:
        blocos = []
    for b in blocos:
        nome, estado, arq = (re.search(rf"^{c}: (.+)$", b, re.M) for c in ("Package", "Status", "Architecture"))
        if nome and estado and estado[1].endswith(" installed"):
            todos.add(nome[1] + (":i386" if arq and arq[1] == "i386" else ""))
    try:
        blocos = (raiz / "var/lib/apt/extended_states").read_text(errors="replace").split("\n\n")
    except OSError:
        blocos = []
    for b in blocos:
        nome, auto, arq = (re.search(rf"^{c}: (.+)$", b, re.M) for c in ("Package", "Auto-Installed", "Architecture"))
        if nome and auto and auto[1] == "1":
            autos.add(nome[1] + (":i386" if arq and arq[1] == "i386" else ""))
    return todos, autos


def do_sistema(p):
    """O que já vem com o sistema novo, ou que ele escolhe conforme o computador."""
    return re.match(r"(linux-(image|headers|modules)|wind(os)?(-|$)|grub|shim)", p)


def faltam(antigo, novo):
    """Os aplicativos que a pessoa tinha posto e que o sistema novo não traz."""
    todos, autos = instalados(antigo)
    return sorted(p for p in todos - autos - instalados(novo)[0] if PACOTE.fullmatch(p) and not do_sistema(p))


def tirados(antigo, novo):
    """Os pacotes dos aplicativos básicos que ela tinha tirado: não voltam."""
    todos, _ = instalados(antigo)
    try:
        catalogo = json.loads((novo / "var/lib/windos/catalogo.json").read_text())
    except (OSError, ValueError):
        return []
    if not todos:
        return []
    def pacotes(a):
        return [p for o in a["origens"] if o["tipo"] != "flathub" for p in o.get("pacotes", [])]
    ficam = {p for a in catalogo.values() if any(x in todos for x in pacotes(a)) for p in pacotes(a)}
    fora = [p for a in catalogo.values() if a.get("marcado") and pacotes(a) and not any(x in todos for x in pacotes(a)) for p in pacotes(a)]
    return sorted({p for p in fora if p not in ficam and PACOTE.fullmatch(p)} & instalados(novo)[0])


def olhar(antigo, topo, em_uso):
    """O que a tela mostra antes de a pessoa decidir."""
    s = os.statvfs(topo)
    livre = s.f_bavail * s.f_frsize
    motivo = "" if all(c.is_dir() for c in camadas()) else "imagem"
    if em_uso:
        motivo = "separado"
    elif not motivo and livre < PRECISA:
        motivo = "espaco"
    voltam = faltam(antigo, CAMADAS / "2-wind.squashfs") if not motivo else []
    lojas = antigo / "var/lib/flatpak/app"
    return {"pode": not motivo, "motivo": motivo, "precisa": PRECISA, "voltam": voltam, "loja": len(list(lojas.iterdir())) if lojas.is_dir() else 0}


def contas(antigo, novo):
    """As pessoas do computador, com a mesma senha, o mesmo número e os mesmos grupos."""
    def ler(raiz, nome):
        try:
            return [l.split(":") for l in (raiz / "etc" / nome).read_text().splitlines() if l]
        except OSError:
            return []

    def gravar(nome, linhas):
        arquivo = novo / "etc" / nome
        # Por cima do que já existe, para manter o dono e as permissões.
        with open(arquivo, "w") as f:
            f.write("".join(":".join(c) + "\n" for c in linhas))

    def gente(numero):
        return numero.isdigit() and 1000 <= int(numero) < 60000
    pessoas = [c for c in ler(antigo, "passwd") if len(c) == 7 and gente(c[2])]
    nomes = {c[0] for c in pessoas}
    if not nomes:
        raise ValueError("não encontrei nenhuma conta no sistema antigo")
    gravar("passwd", [c for c in ler(novo, "passwd") if c[0] not in nomes] + pessoas)
    # A senha do administrador "root" também continua como estava (trancada, de fábrica).
    antigas = {c[0]: c for c in ler(antigo, "shadow")}
    gravar("shadow", [antigas.get(c[0], c) if c[0] == "root" else c for c in ler(novo, "shadow") if c[0] not in nomes] + [antigas[n] for n in antigas if n in nomes])
    for nome in ("group", "gshadow"):
        velhos, novos = ler(antigo, nome), ler(novo, nome)
        dela = {c[0] for c in ler(antigo, "group") if gente(c[2])}
        ja = {c[0] for c in novos}
        dentro = {c[0]: [p for p in c[3].split(",") if p in nomes] for c in velhos if len(c) == 4}
        for c in novos:
            membros = [p for p in c[3].split(",") if p]
            c[3] = ",".join(membros + [p for p in dentro.get(c[0], []) if p not in membros])
        gravar(nome, novos + [c for c in velhos if c[0] in dela and c[0] not in ja])
    for nome in ("subuid", "subgid"):
        if (novo / "etc" / nome).exists():
            gravar(nome, [c for c in ler(novo, nome) if c[0] not in nomes] + [c for c in ler(antigo, nome) if c[0] in nomes])


def copiar(de, para, rodar):
    """Na mesma partição o Btrfs não duplica os dados: copia na hora e sem ocupar espaço."""
    if not de.exists() and not de.is_symlink():
        return
    if para.is_dir() and not para.is_symlink():
        shutil.rmtree(para)
    elif para.exists() or para.is_symlink():
        para.unlink()
    para.parent.mkdir(parents=True, exist_ok=True)
    rodar("cp", "-a", "--reflink=auto", de, para)


def levar(antigo, novo, rodar):
    for c in LEVAR:
        copiar(antigo / c, novo / c, rodar)
    contas(antigo, novo)
    # Pastas que a pessoa criou fora da pasta pessoal: /srv, /opt e as soltas na raiz.
    donos = subprocess.run(["dpkg-query", f"--admindir={antigo}/var/lib/dpkg", "-S", "/opt/*"], capture_output=True, text=True).stdout
    for pasta in ("srv", "opt"):
        for p in sorted((antigo / pasta).iterdir()) if (antigo / pasta).is_dir() else []:
            if not re.search(rf": /{pasta}/{re.escape(p.name)}(/|$)", donos, re.M) and not (novo / pasta / p.name).exists():
                copiar(p, novo / pasta / p.name, rodar)
    for p in sorted(antigo.iterdir()):
        if not (novo / p.name).exists() and not (novo / p.name).is_symlink() and p.name not in ("lost+found", "swapfile", "swap.img"):
            copiar(p, novo / p.name, rodar)
    # Onde os outros discos aparecem.
    for linha in (novo / "etc/fstab").read_text().splitlines():
        c = linha.split()
        if len(c) > 2 and c[1].startswith("/") and ".." not in c[1]:
            (novo / c[1].lstrip("/")).mkdir(parents=True, exist_ok=True)


def deixar_lista(antigo, novo):
    """Para o sistema novo pôr de volta, sozinho, quando houver internet. Só nomes de pacote."""
    lista = faltam(antigo, novo)
    if lista:
        arquivo = novo / "var/lib/windos/aplicativos-de-volta"
        arquivo.write_text("\n".join(lista) + "\n")
        os.chmod(arquivo, 0o644)
    return lista


def grub_de_antes(antigo, novo):
    """Até o GRUB ser refeito, no fim, o do começo do disco é o antigo, e só lê os módulos da própria versão."""
    for m in ("i386-pc", "x86_64-efi", "fonts"):
        if (antigo / "boot/grub" / m).is_dir():
            copiar(antigo / "boot/grub" / m, novo / "boot/grub" / m, lambda *c: subprocess.run([str(x) for x in c], check=True))


def acertar_menu(novo):
    """O menu foi feito com o sistema em @novo, e ele vai se chamar @."""
    arquivo = novo / "boot/grub/grub.cfg"
    texto = arquivo.read_text()
    arquivo.write_text(re.sub(r"@novo\b", "@", texto))
    if "/@/boot/vmlinuz-" not in arquivo.read_text():
        raise ValueError("o menu de ligar novo não saiu como devia")


def trocar(topo, rodar, kernel):
    agora = datetime.now().strftime("%Y-%m-%d_%H-%M-%S")
    pasta = topo / "@copias" / agora
    antes = rodar("btrfs", "inspect-internal", "rootid", topo / "@").strip()
    if not antes.isdecimal():
        raise ValueError("ID do sistema inválido")
    pasta.mkdir(parents=True)
    (pasta / "info").write_text(f"tipo=reinstalar\ncomentario=Antes de reinstalar o sistema\nkernel={kernel}\nraiz_antes={antes}\n")
    os.sync()
    rodar("mv", "--exchange", "--no-target-directory", topo / "@novo", topo / "@")
    rodar("mv", topo / "@novo", pasta / "sistema")
    os.sync()


def guardar_recuperacao(topo, rodar):
    """Do pendrive, que é mais novo, a Recuperação do menu de ligar também se renova."""
    if not (PENDRIVE / "1-sistema.squashfs").exists() or shutil.disk_usage(topo).free < 5e9:
        return
    nova = topo / "@recuperacao/nova"
    shutil.rmtree(nova, ignore_errors=True)
    nova.mkdir(parents=True)
    rodar("rsync", "-rt", f"{PENDRIVE}/", f"{nova}/")
    os.sync()
    if (topo / "@recuperacao/live").exists():
        rodar("mv", "--exchange", "--no-target-directory", nova, topo / "@recuperacao/live")
        shutil.rmtree(nova)
    else:
        nova.rename(topo / "@recuperacao/live")
