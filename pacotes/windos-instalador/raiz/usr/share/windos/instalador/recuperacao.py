"""Conserta um Wind OS já instalado, de fora dele. Usado pela Recuperação do menu de ligar e pela do pendrive.

Antes de ler qualquer coisa de dentro do sistema, pede a senha de um administrador dele. Cada ação é uma função daqui, com
o que vem da tela conferido: a tela não manda comando nenhum.
"""
import ctypes
import json
import os
import re
import shutil
import stat
import tempfile
import subprocess
import threading
import time
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path

import reinstalar

ALVO = Path("/run/windos-alvo")
TOPO = Path("/run/windos-topo")
NOVO = Path("/run/windos-novo")
COPIA = re.compile(r"\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d")
KERNEL = re.compile(r"[\w.+~-]{3,80}")
AMBIENTE = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "HOME": "/root", "LC_ALL": "C.UTF-8", "DEBIAN_FRONTEND": "noninteractive",
            "APT_LISTCHANGES_FRONTEND": "none", "NEEDRESTART_MODE": "l"}


class Erro(Exception):
    pass


aberto = {}       # o sistema em que a pessoa já entrou com a senha
erradas = []      # quando foram as últimas senhas erradas
tarefa = {"andando": False, "oque": "", "passo": "", "feito": 0, "linhas": [], "erro": "", "pronto": ""}
trava = threading.RLock()
terminal_proc = None


def terminal_aberto():
    return terminal_proc is not None and terminal_proc.poll() is None


def rodar(*comando, entrada=None):
    r = subprocess.run([str(c) for c in comando], capture_output=True, text=True, input=entrada, env=AMBIENTE)
    if r.returncode:
        raise Erro((r.stderr or r.stdout).strip()[-1500:] or f"{comando[0]} não funcionou")
    return r.stdout


# Achar e entrar.


@contextmanager
def somente_leitura(disco, subvol):
    """Uma partição ainda não autorizada nunca é montada para escrita nem reproduz o journal."""
    pasta = Path(tempfile.mkdtemp(prefix="windos-espia-", dir="/run"))
    montou = False
    try:
        rodar("mount", "-t", "btrfs", "-o", f"ro,rescue=nologreplay,nosuid,nodev,noexec,{subvol}", disco, pasta)
        montou = True
        yield pasta
    finally:
        if montou:
            rodar("umount", pasta)
        pasta.rmdir()


def ler_sem_atalhos(raiz, caminho, limite=1 << 20):
    """Lê um arquivo regular dentro do sistema, sem seguir atalhos para o sistema de recuperação."""
    partes = Path(caminho).parts
    if not partes or any(p in ("/", "..", ".") for p in partes):
        raise ValueError("caminho inválido")
    diretorio = os.open(raiz, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        for nome in partes[:-1]:
            proximo = os.open(nome, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=diretorio)
            os.close(diretorio)
            diretorio = proximo
        arquivo = os.open(partes[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=diretorio)
        with os.fdopen(arquivo, "rb") as f:
            info = os.fstat(f.fileno())
            if not stat.S_ISREG(info.st_mode) or info.st_size > limite:
                raise ValueError("arquivo inválido")
            dados = f.read(limite + 1)
            if len(dados) > limite:
                raise ValueError("arquivo muito grande")
            return dados.decode("utf-8")
    finally:
        os.close(diretorio)


def sistemas(_=None):
    """Os Wind OS instalados nos discos deste computador. Só o que serve para escolher: disco, tamanho e versão."""
    achados = []
    dados = json.loads(rodar("lsblk", "--json", "--bytes", "--output", "PATH,FSTYPE,UUID,SIZE,PKNAME,MODEL,TYPE"))
    planos = []
    def juntar(lista, modelo):
        for d in lista:
            m = d.get("model") or modelo
            planos.append(d | {"model": m})
            juntar(d.get("children", []), m)
    juntar(dados["blockdevices"], "")
    for d in planos:
        if d["fstype"] != "btrfs" or not d["uuid"] or any(a["uuid"] == d["uuid"] for a in achados):
            continue
        try:
            with somente_leitura(d["path"], "subvolid=5") as espia:
                texto = ler_sem_atalhos(espia, "@/usr/lib/os-release", 64 * 1024)
                if re.search(r"^ID=windos$", texto, re.M):
                    achados.append({"uuid": d["uuid"], "disco": (d["model"] or "").strip(), "tamanho": d["size"]})
        except (Erro, OSError, ValueError):
            pass
    return achados


def montar(uuid):
    soltar()
    TOPO.mkdir(exist_ok=True)
    rodar("mount", "-t", "btrfs", "-o", "rw,noatime,compress=zstd:1,subvolid=5", f"/dev/disk/by-uuid/{uuid}", TOPO)
    montar_raiz(uuid, "@", ALVO, home=True)


def montar_raiz(uuid, qual, pasta, home):
    disco = f"/dev/disk/by-uuid/{uuid}"
    pasta.mkdir(exist_ok=True)
    rodar("mount", "-t", "btrfs", "-o", f"rw,noatime,compress=zstd:1,subvol={qual}", disco, pasta)
    for sub, onde in (("@home", "home"), ("@cache", "var/cache"), ("@log", "var/log")):
        if (TOPO / sub).is_dir() and (home or sub != "@home"):
            rodar("mount", "-t", "btrfs", "-o", f"rw,noatime,subvol={sub}", disco, pasta / onde)


def preparar(ALVO=ALVO, partida=True):
    """O que os programas de dentro do sistema esperam encontrar para rodar."""
    if os.path.ismount(ALVO / "proc"):
        return
    rodar("mount", "-t", "proc", "proc", ALVO / "proc")
    rodar("mount", "-t", "sysfs", "sys", ALVO / "sys")
    rodar("mount", "--rbind", "--make-rslave", "/dev", ALVO / "dev")
    rodar("mount", "-t", "tmpfs", "tmpfs", ALVO / "run")
    rodar("mount", "-t", "tmpfs", "tmpfs", ALVO / "tmp")
    (ALVO / "run/udev").mkdir()
    rodar("mount", "--bind", "/run/udev", ALVO / "run/udev")
    if partida and Path("/sys/firmware/efi/efivars").is_dir():
        subprocess.run(["mount", "-t", "efivarfs", "efivarfs", str(ALVO / "sys/firmware/efi/efivars")])
        for linha in (ALVO / "etc/fstab").read_text().splitlines():
            c = linha.split()
            if len(c) > 2 and c[1] == "/boot/efi" and re.fullmatch(r"UUID=[0-9A-Fa-f-]+", c[0]):
                rodar("mount", "/dev/disk/by-uuid/" + c[0][5:], ALVO / "boot/efi")
    # A internet daqui serve para o que precisar baixar.
    nomes = ALVO / "etc/resolv.conf"
    if not nomes.exists() and Path("/etc/resolv.conf").exists():
        (ALVO / "run/systemd/resolve").mkdir(parents=True, exist_ok=True)
        try:
            alvo = ALVO / os.path.realpath(nomes, strict=False).lstrip("/") if not nomes.is_symlink() else ALVO / os.readlink(nomes).lstrip("/.")
            alvo.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile("/etc/resolv.conf", alvo)
        except OSError:
            pass


def soltar():
    for pasta in (NOVO, ALVO, TOPO):
        subprocess.run(["umount", "--recursive", "--lazy", str(pasta)], capture_output=True)


def crypt(senha, marca):
    c = ctypes.CDLL("libcrypt.so.1")
    c.crypt.restype = ctypes.c_char_p
    return (c.crypt(senha.encode(), marca.encode()) or b"").decode()


def administradores(raiz):
    grupo = next((l for l in ler_sem_atalhos(raiz, "etc/group").splitlines() if l.startswith("sudo:")), "")
    nomes = set(filter(None, grupo.rpartition(":")[2].split(",")))
    for linha in ler_sem_atalhos(raiz, "etc/shadow").splitlines():
        campos = linha.split(":")
        if len(campos) < 2:
            continue
        nome, marca = campos[:2]
        if nome in nomes and marca.startswith("$"):
            yield nome, marca


def entrar(d):
    """A senha de quem administra o sistema instalado. Errando muito, espera cada vez mais."""
    uuid, senha = str(d.get("sistema", "")), str(d.get("senha", ""))
    with trava:
        if tarefa["andando"] or terminal_aberto():
            return {"certo": False}
        if aberto:
            aberto.clear()
            soltar()
        if not re.fullmatch(r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", uuid) or not senha or "\0" in senha or len(senha) > 1024:
            return {"certo": False}
        agora = time.monotonic()
        erradas[:] = [t for t in erradas if agora - t < 600]
        espera = 0 if len(erradas) < 5 else min(300, 15 * 2 ** (len(erradas) - 5)) - (agora - erradas[-1])
        if espera > 0:
            return {"certo": False, "espera": int(espera) + 1}
        time.sleep(1)
        import hmac
        try:
            if not any(s["uuid"] == uuid for s in sistemas()):
                return {"certo": False}
            # Confere a senha sem montar a raiz para escrita.
            with somente_leitura(f"/dev/disk/by-uuid/{uuid}", "subvol=@") as raiz:
                certas = [nome for nome, marca in administradores(raiz) if hmac.compare_digest(crypt(senha, marca), marca)]
        except (Erro, OSError, ValueError):
            certas = []
        if not certas:
            erradas.append(time.monotonic())
            return {"certo": False}
        try:
            montar(uuid)
        except (Erro, OSError):
            soltar()
            return {"certo": False}
        aberto["uuid"] = uuid
        # A data das cópias é a do fuso do sistema instalado, não a do pendrive.
        fuso = os.readlink(ALVO / "etc/localtime").partition("zoneinfo/")[2] if (ALVO / "etc/localtime").is_symlink() else ""
        if re.fullmatch(r"[A-Za-z0-9_+-]+(/[A-Za-z0-9_+-]+){0,2}", fuso):
            os.environ["TZ"] = fuso
            time.tzset()
        return {"certo": True}


def sair(_=None):
    with trava:
        if tarefa["andando"] or terminal_aberto():
            return {"certo": False}
        aberto.clear()
        soltar()
        return {"certo": True}


# Olhar.


def tamanho(pasta):
    try:
        return int(rodar("du", "-sxB1", pasta).split()[0])
    except (Erro, ValueError, IndexError):
        return 0


def copias():
    lista = []
    pasta = TOPO / "@copias"
    for p in sorted(pasta.iterdir(), reverse=True) if pasta.is_dir() else []:
        if COPIA.fullmatch(p.name) and (p / "sistema").is_dir():
            info = dict(l.partition("=")[::2] for l in (p / "info").read_text().splitlines()) if (p / "info").exists() else {}
            lista.append({"id": p.name, "tipo": info.get("tipo", ""), "comentario": info.get("comentario", "")})
    return lista


def ordem(v):
    return [int(n) if n.isdigit() else -1 for n in re.split(r"(\d+)", v)]


def kernels():
    tem = [p.name.removeprefix("vmlinuz-") for p in (ALVO / "boot").glob("vmlinuz-*")]
    return sorted((v for v in tem if KERNEL.fullmatch(v)), key=ordem, reverse=True)


def ler(caminho):
    try:
        return (ALVO / caminho).read_text().strip()
    except OSError:
        return ""


def cache_pessoal(relativo):
    """Não deixe os atalhos de uma pessoa escolherem o usuário/arquivo a apagar."""
    home = ALVO / "home"
    if home.is_symlink():
        return []
    pastas = []
    for pessoa in home.glob("*"):
        try:
            if pessoa.is_symlink() or not pessoa.is_dir():
                continue
            dono = pessoa.stat()
            if dono.st_uid < 1000 or dono.st_uid == 65534:
                continue
            p = pessoa
            for parte in Path(relativo).parts:
                p = p / parte
                if p.is_symlink() or not p.is_dir():
                    break
            else:
                if p.stat().st_uid == dono.st_uid:
                    pastas.append(p)
        except OSError:
            continue
    return pastas


def lixeiras():
    return cache_pessoal(".local/share/Trash")


def miniaturas():
    return cache_pessoal(".cache/thumbnails")


def kernels_velhos():
    lista = kernels()
    bons = [v for v in ler("var/lib/windos/kernels-bons").split() if v in lista]
    return [v for v in lista if v not in lista[:1] + bons[-1:] + [escolhido()]]


def escolhido():
    versao, _, mais_novo = ler("var/lib/windos/kernel-escolhido").partition(" ")
    return versao if versao in kernels() and kernels()[0] == mais_novo else ""


def olhar(_=None):
    s = os.statvfs(ALVO)
    livre, total = s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize
    lista = kernels()
    return {
        "livre": livre, "total": total, "cheio": livre < min(total * 0.05, 5e9),
        "copias": copias(), "kernels": lista, "escolhido": escolhido(),
        "bons": ler("var/lib/windos/kernels-bons").split(), "pela_metade": pela_metade(), "outro_modo": outro_modo(),
        "limpar": [
            {"id": "pacotes", "ocupa": tamanho(ALVO / "var/cache/apt/archives")},
            {"id": "registros", "ocupa": max(0, tamanho(ALVO / "var/log/journal") - 50_000_000)},
            {"id": "copias", "ocupa": 0, "quantas": max(0, len(copias()) - 1)},
            {"id": "kernels", "ocupa": sum(tamanho(ALVO / f"usr/lib/modules/{v}") + tamanho(ALVO / f"boot/initrd.img-{v}") for v in kernels_velhos()), "quantas": len(kernels_velhos())},
            {"id": "lixeira", "ocupa": sum(map(tamanho, lixeiras()))},
            {"id": "miniaturas", "ocupa": sum(map(tamanho, miniaturas()))},
        ],
    }


def pela_metade():
    """Se uma instalação de pacotes parou no meio."""
    try:
        estado = (ALVO / "var/lib/dpkg/status").read_text(errors="replace")
    except OSError:
        return True
    return bool(re.search(r"^Status: \S+ (reinstreq|ok (unpacked|half-installed|half-configured|triggers-pending|triggers-awaited))", estado, re.M)) or any((ALVO / "var/lib/dpkg/updates").glob("[0-9]*"))


# Fazer. Cada coisa demorada roda à parte, e a tela pergunta como está.


def dizer(passo):
    tarefa.update(passo=passo, feito=0)


def dentro(*comando, raiz=ALVO):
    """Roda no sistema instalado, guardando o que aparece."""
    if raiz == ALVO:
        preparar()
    p = subprocess.Popen(["chroot", str(raiz), *comando], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, text=True, errors="replace", env=AMBIENTE)
    for linha in p.stdout:
        tarefa["linhas"] = (tarefa["linhas"] + [linha.rstrip()[:300]])[-200:]
    if p.wait():
        raise Erro("\n".join(tarefa["linhas"][-6:]) or f"{comando[0]} não funcionou")


def copiar(de, para):
    """Copia tudo, dizendo quanto já foi."""
    p = subprocess.Popen(["rsync", "-aHAX", "--numeric-ids", "--no-inc-recursive", "--info=progress2", f"{de}/", f"{para}/"],
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, text=True, errors="replace", env=AMBIENTE)
    for linha in p.stdout:
        if quanto := re.match(r"\s*[\d.,]+\w*\s+(\d+)%", linha):
            tarefa["feito"] = int(quanto[1])
        else:
            tarefa["linhas"] = (tarefa["linhas"] + [linha.rstrip()[:300]])[-200:]
    if p.wait():
        raise Erro("\n".join(tarefa["linhas"][-6:]) or "a cópia não funcionou")


def menu_de_ligar():
    dizer("menu")
    dentro("update-grub")


def comecar(funcao, *dados, oque=""):
    with trava:
        if tarefa["andando"] or terminal_aberto():
            return {"certo": False}
        tarefa.update(andando=True, oque=oque, passo="", feito=0, linhas=[], erro="", pronto="")

    def trabalhar():
        try:
            tarefa["pronto"] = funcao(*dados) or "sim"
        except (Erro, OSError, ValueError, StopIteration, subprocess.SubprocessError) as e:
            tarefa["erro"] = str(e)[-1500:]
        finally:
            subprocess.run(["sync"])
            tarefa["andando"] = False
    threading.Thread(target=trabalhar).start()
    return {"certo": True}


def voltar(d):
    copia = str(d.get("copia", ""))
    if copia not in [c["id"] for c in copias()]:
        return {"certo": False}

    def fazer():
        dizer("voltar")
        uuid = aberto["uuid"]
        # A troca mexe na raiz: nada de dentro pode estar em uso.
        subprocess.run(["umount", "--recursive", "--lazy", str(ALVO)], capture_output=True)
        rodar("/usr/lib/windos/voltar", TOPO, copia, datetime.now().strftime("%Y-%m-%d_%H-%M-%S"))
        montar(uuid)
        return "reiniciar"
    return comecar(fazer)


def usar_kernel(d):
    versao = str(d.get("versao", ""))
    if versao and versao not in kernels():
        return {"certo": False}

    def fazer():
        escolha = ALVO / "var/lib/windos/kernel-escolhido"
        if versao:
            escolha.parent.mkdir(parents=True, exist_ok=True)
            # Vale até chegar um kernel mais novo que os de agora.
            escolha.write_text(f"{versao} {kernels()[0]}\n")
            if not (ALVO / f"boot/initrd.img-{versao}").exists():
                dizer("initrd")
                dentro("update-initramfs", "-c", "-k", versao)
        else:
            escolha.unlink(missing_ok=True)
        menu_de_ligar()
        return "reiniciar"
    return comecar(fazer)


def kernel_novo(_):
    """Baixa de novo o kernel mais novo do Debian, assinado, pelos repositórios que o sistema já usa."""
    def fazer():
        dizer("baixar")
        dentro("apt-get", "-q", "update")
        nome = next((l.split()[1].rstrip(",") for l in rodar("chroot", ALVO, "apt-cache", "depends", "linux-image-amd64").splitlines()
                     if re.match(r"\s*Depends: linux-image-\d", l)), None)
        if not nome:
            raise Erro("Não encontrei o kernel no repositório.")
        dizer("kernel")
        dentro("apt-get", "-q", "-y", "-o", "Dpkg::Options::=--force-confold", "install", "--reinstall", "--no-install-recommends", "linux-image-amd64", nome.split(":")[0])
        (ALVO / "var/lib/windos/kernel-escolhido").unlink(missing_ok=True)
        menu_de_ligar()
        return "reiniciar"
    return comecar(fazer)


def limpar(d):
    itens = [i for i in d.get("itens", []) if i in ("pacotes", "registros", "copias", "kernels", "lixeira", "miniaturas")]

    def fazer():
        dizer("limpar")
        # Um disco sem nenhum espaço não deixa nem apagar pastas grandes: começa pelo que o Btrfs solta de uma vez.
        if "copias" in itens:
            for c in copias()[1:]:
                pasta = TOPO / "@copias" / c["id"]
                subprocess.run(["btrfs", "property", "set", "-f", "-ts", str(pasta / "sistema"), "ro", "false"], capture_output=True)
                rodar("btrfs", "subvolume", "delete", "--recursive", pasta / "sistema")
                shutil.rmtree(pasta)
        if "pacotes" in itens:
            for f in (ALVO / "var/cache/apt/archives").rglob("*.deb"):
                f.unlink()
        if "registros" in itens and (ALVO / "var/log/journal").is_dir():
            rodar("journalctl", f"--directory={ALVO}/var/log/journal", "--vacuum-size=50M")
        for quais, pastas in (("lixeira", lixeiras()), ("miniaturas", miniaturas())):
            for pasta in pastas if quais in itens else []:
                # Como o dono da pasta, e não como administrador: um atalho posto ali não leva a apagar o que não é dele.
                dono = (ALVO / "home" / pasta.relative_to(ALVO / "home").parts[0]).stat()
                if dono.st_uid < 1000 or dono.st_uid == 65534:
                    continue
                subprocess.run(["chroot", f"--userspec={dono.st_uid}:{dono.st_gid}", str(ALVO), "find", "/" + str(pasta.relative_to(ALVO)), "-xdev", "-mindepth", "1", "-delete"],
                               capture_output=True, env=AMBIENTE)
        if "copias" in itens:
            rodar("btrfs", "subvolume", "sync", TOPO)
        velhos = kernels_velhos() if "kernels" in itens else []
        if velhos:
            dizer("kernels")
            nomes = [n for v in velhos for n in rodar("dpkg-query", f"--admindir={ALVO}/var/lib/dpkg", "-W", "-f", "${Package}\n", f"linux-image-{v}*").split()]
            dentro("apt-get", "-q", "-y", "purge", *nomes)
        return "sim"
    return comecar(fazer)


def consertar(_):
    """Termina instalações que pararam no meio e refaz o que liga o computador. O que não der certo não impede o resto."""
    if outro_modo():
        return {"certo": False}

    def fazer():
        falhou = []
        def tentar(passo, *comando):
            dizer(passo)
            try:
                dentro(*comando)
            except Erro as e:
                falhou.append(str(e))
        tentar("pacotes", "dpkg", "--configure", "-a", "--force-confdef", "--force-confold")
        tentar("pacotes", "apt-get", "-q", "-y", "-o", "Dpkg::Options::=--force-confold", "--fix-broken", "install")
        for v in kernels():
            tentar("initrd", "update-initramfs", "-c", "-k", v)
        dizer("menu")
        try:
            por_partida()
        except Erro as e:
            falhou.append(str(e))
        tentar("menu", "update-grub")
        if falhou:
            raise Erro("\n\n".join(falhou))
        return "reiniciar"
    return comecar(fazer, oque="consertar")


def outro_modo():
    """O pendrive ligou de um jeito e o sistema instalado liga do outro: daqui não dá para mexer no que liga o computador."""
    uefi = any(l.split()[1:2] == ["/boot/efi"] for l in ler("etc/fstab").splitlines())
    if uefi == Path("/sys/firmware/efi/efivars").is_dir():
        return ""
    return "uefi" if uefi else "bios"


def por_partida():
    """Instala o GRUB no disco, do jeito que este computador liga."""
    if Path("/sys/firmware/efi/efivars").is_dir():
        dentro("grub-install", "--target=x86_64-efi", "--efi-directory=/boot/efi", "--bootloader-id=debian")
    else:
        disco = rodar("lsblk", "-no", "PKNAME", os.path.realpath(f"/dev/disk/by-uuid/{aberto['uuid']}")).split()[0]
        dentro("grub-install", "--target=i386-pc", f"/dev/{disco}")


def reinstalar_ver(_=None):
    volta = reinstalar.olhar(ALVO, TOPO, os.path.ismount(ALVO / "boot"))
    return volta | {"pode": False, "motivo": "modo"} if outro_modo() else volta


def reinstalar_sistema(_):
    """Um sistema novo no lugar deste, com as contas, os arquivos, as redes e os aplicativos."""
    if not reinstalar_ver()["pode"]:
        return {"certo": False}

    def fazer():
        uuid, efi = aberto["uuid"], Path("/sys/firmware/efi/efivars").is_dir()
        fonte = Path("/run/windos-fonte")
        fora = []
        criou = False
        registro = None
        kernel = next((v for v in reversed(ler("var/lib/windos/kernels-bons").split()) if v in kernels()), (kernels() or [""])[0])
        if (TOPO / "@novo").exists() or (TOPO / "@novo").is_symlink():
            raise Erro("Existe uma troca pendente (@novo); nenhum sistema foi apagado.")
        def limpar_restos():
            subprocess.run(["umount", "--recursive", str(NOVO)], capture_output=True)
            if criou and (TOPO / "@novo").exists():
                rodar("btrfs", "subvolume", "delete", "--recursive", TOPO / "@novo")
            if criou and registro:
                shutil.rmtree(registro, ignore_errors=True)
        try:
            dizer("copiar")
            limpar_restos()
            registro = reinstalar.registrar(TOPO, rodar, kernel)
            rodar("btrfs", "subvolume", "create", TOPO / "@novo")
            criou = True
            fonte.mkdir(exist_ok=True)
            rodar("mount", "-t", "overlay", "overlay", "-o", "ro,lowerdir=" + ":".join(str(c) for c in reinstalar.camadas()), fonte)
            copiar(fonte, TOPO / "@novo")
            montar_raiz(uuid, "@novo", NOVO, home=False)
            dizer("levar")
            fora = reinstalar.tirados(ALVO, NOVO)
            reinstalar.levar(ALVO, NOVO, rodar)
            reinstalar.deixar_lista(ALVO, NOVO)
            preparar(NOVO, partida=False)
            if fora:
                try:
                    dentro("apt-get", "-q", "-y", "purge", *fora, raiz=NOVO)
                    dentro("apt-get", "-q", "-y", "--purge", "autoremove", raiz=NOVO)
                except Erro:
                    # Sobrar um aplicativo não é motivo para desistir.
                    pass
            dizer("initrd")
            for nome in ("grub-efi-amd64" if efi else "grub-pc", "windos-partida"):
                achado = next(reinstalar.GRUBS.glob(f"{nome}_*.deb"))
                shutil.copy(achado, NOVO / "tmp" / achado.name)
                dentro("dpkg", "-i", f"/tmp/{achado.name}", raiz=NOVO)
            dentro("update-initramfs", "-c", "-k", "all", raiz=NOVO)
            dizer("menu")
            reinstalar.grub_de_antes(ALVO, NOVO)
            dentro("update-grub", raiz=NOVO)
            reinstalar.acertar_menu(NOVO)
        except Exception:
            subprocess.run(["umount", str(fonte)], capture_output=True)
            limpar_restos()
            raise
        subprocess.run(["umount", str(fonte)], capture_output=True)
        # Daqui para a frente o computador já liga com o novo, mesmo se algo falhar.
        dizer("trocar")
        subprocess.run(["umount", "--recursive", "--lazy", str(NOVO)], capture_output=True)
        subprocess.run(["umount", "--recursive", "--lazy", str(ALVO)], capture_output=True)
        reinstalar.trocar(TOPO, rodar, registro)
        montar(uuid)
        dizer("menu")
        por_partida()
        dentro("update-grub")
        reinstalar.guardar_recuperacao(TOPO, rodar)
        return "reinstalado"
    return comecar(fazer)


def terminal(_):
    """Um terminal de administrador já dentro do sistema instalado."""
    if tarefa["andando"] or terminal_aberto():
        return {"certo": False}
    preparar()
    tela = Path("/run/windos-instalador/tela").read_text().strip()
    ingles = os.environ.get("LANG", "").startswith("en")
    frase = "This is the installed system, as administrator. Type exit to go back." if ingles else "Este é o sistema instalado, como administrador. Digite exit para voltar."
    global terminal_proc
    terminal_proc = subprocess.Popen(["foot", "--fullscreen", "--title=Terminal", "--font=monospace:size=12", "--override=pad=16x12", "chroot", str(ALVO), "/bin/bash", "-c", 'echo "$1"; echo; exec bash -l', "-", frase],
                     env=AMBIENTE | {"WAYLAND_DISPLAY": tela, "XDG_RUNTIME_DIR": "/run/windos-instalador", "TERM": "foot", "LC_ALL": "", "LANG": "en_US.UTF-8" if ingles else "pt_BR.UTF-8"})
    return {"certo": True}


def reiniciar(d):
    if not sair()["certo"]:
        return {"certo": False}
    subprocess.Popen(["systemctl", "poweroff" if d.get("desligar") else "reboot"])
    return {"certo": True}


def com_senha(funcao):
    def conferir(d):
        with trava:
            if not aberto:
                raise PermissionError("falta a senha")
            return funcao(d)
    return conferir


LER = {"/rec/sistemas": sistemas, "/rec/olhar": com_senha(olhar), "/rec/reinstalar-ver": com_senha(reinstalar_ver), "/rec/andamento": com_senha(lambda _: tarefa | {"linhas": tarefa["linhas"][-1:]})}
MANDAR = {"/rec/entrar": entrar, "/rec/sair": sair, "/rec/reiniciar": reiniciar} | {
    f"/rec/{n}": com_senha(f) for n, f in {"voltar": voltar, "kernel": usar_kernel, "kernel-novo": kernel_novo, "limpar": limpar, "consertar": consertar, "reinstalar": reinstalar_sistema, "terminal": terminal}.items()}
