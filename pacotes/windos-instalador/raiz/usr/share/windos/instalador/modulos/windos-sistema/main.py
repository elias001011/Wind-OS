"""Idioma, teclado, fuso, redes e aplicativos do sistema recém-copiado."""
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

import libcalamares
from libcalamares.utils import debug, target_env_process_output, warning

gs = libcalamares.globalstorage


def pretty_name():
    return "Preparando o sistema" if gs.value("windos_idioma") != "en" else "Setting up the system"


def dizer(pt, ingles, quanto):
    # A tela da instalação lê daqui, pelo ajudante. A frase do Calamares só muda de um módulo para outro.
    Path("/run/windos-instalador/passo").write_text(ingles if gs.value("windos_idioma") == "en" else pt)
    libcalamares.job.setprogress(quanto)


def dentro(*comando):
    """Roda no sistema novo, sem perguntas."""
    debug("windos: " + " ".join(comando))
    target_env_process_output(["env", "DEBIAN_FRONTEND=noninteractive", "LC_ALL=C.UTF-8", *comando])


def tem_windows():
    r = subprocess.run(["lsblk", "-n", "-o", "FSTYPE"], capture_output=True, text=True)
    return any(f in ("ntfs", "BitLocker") for f in r.stdout.split())


def run():
    try:
        return sistema()
    except (OSError, ValueError, subprocess.CalledProcessError) as e:
        saida = (getattr(e, "output", None) or str(e)).strip()[-1500:]
        return ("Could not set up the new system" if gs.value("windos_idioma") == "en" else "Não consegui preparar o sistema novo", saida)


def por_que(erro):
    return (getattr(erro, "output", None) or str(erro))[-1500:]


def do_pendrive(raiz, catalogo):
    """O que foi marcado a mais, dos pacotes do pendrive. Não derruba a instalação: devolve o que não entrou."""
    mais = [n for n in (gs.value("windos_mais") or "").split() if n in catalogo]
    if not mais:
        return []
    pasta = raiz / "run/windos-pacotes"
    pasta.mkdir(parents=True, exist_ok=True)
    subprocess.run(["mount", "--bind", "/run/live/medium/pacotes", str(pasta)], check=True)
    try:
        dizer("Instalando os programas a mais", "Installing the extra apps", 0.25)
        dentro("windos-aplicativos", "instalar", "--pendrive", "/run/windos-pacotes", *mais)
        return []
    except subprocess.CalledProcessError as e:
        warning(f"windos: não consegui instalar {mais}: {por_que(e)}")
        tem = subprocess.run(["dpkg-query", f"--admindir={raiz}/var/lib/dpkg", "-W", "-f", "${Package} ${db:Status-Status}\n"], capture_output=True, text=True).stdout.split("\n")
        return [catalogo[n]["nome"] for n in mais if any(f"{p} installed" not in tem for o in catalogo[n]["origens"][:1] for p in o.get("pacotes", []))]
    finally:
        subprocess.run(["umount", str(pasta)])


# Com internet. Cada parte tenta sozinha: se a conexão cair no meio, o sistema do pendrive continua inteiro.

AMBIENTES = {"kde": ("KDE Plasma", "sddm"), "cinnamon": ("Cinnamon", "lightdm")}
APT = ["apt-get", "-q", "-y", "-o", "Dpkg::Options::=--force-confold", "-o", "Acquire::Retries=3"]


def da_internet(raiz, catalogo):
    faltou = []

    def tentar(nome, *comandos):
        try:
            for c in comandos:
                dentro(*c)
            return True
        except subprocess.CalledProcessError as e:
            warning(f"windos: {nome}: {por_que(e)}")
            faltou.append(nome)
            return False

    # Os nomes da internet se acham com o que o pendrive já usa.
    nomes, criado = raiz / "etc/resolv.conf", False
    if not nomes.exists():
        nomes.unlink(missing_ok=True)
        nomes.touch()
        criado = True
    subprocess.run(["mount", "--bind", "/etc/resolv.conf", str(nomes)], check=False)
    try:
        if not tentar({"pt": "o que viria da internet", "en": "everything from the internet"}, ["apt-get", "-q", "-o", "Acquire::Retries=3", "update"]):
            # As versões novas da Wind e do Wind OS vêm de outro lugar. Se só ele falhou, o resto não precisa esperar.
            nossas = [f for f in (raiz / "etc/apt/sources.list.d").glob("wind*.sources") if f.name in ("wind.sources", "windos.sources")]
            fora = raiz / "tmp/fontes-nossas"
            fora.mkdir(exist_ok=True)
            for f in nossas:
                shutil.move(f, fora / f.name)
            try:
                if not nossas or not tentar(faltou.pop(), ["apt-get", "-q", "-o", "Acquire::Retries=3", "update"]):
                    return faltou
            finally:
                for f in nossas:
                    shutil.move(fora / f.name, f)
        if gs.value("windos_atualizar"):
            dizer("Atualizando o sistema", "Updating the system", 0.42)
            tentar({"pt": "atualizações", "en": "updates"}, [*APT, "full-upgrade"])
        if gs.value("windos_nvidia"):
            dizer("Instalando o driver da NVIDIA", "Installing the NVIDIA driver", 0.5)
            tentar({"pt": "driver da NVIDIA", "en": "NVIDIA driver"}, [*APT, "--no-install-recommends", "install", "linux-headers-amd64", "nvidia-driver"])
        if gs.value("windos_ambiente") in AMBIENTES:
            trocar_ambiente(raiz, gs.value("windos_ambiente"), tentar)
        pedidos = [p for p in (gs.value("windos_online") or "").split() if re.fullmatch(r"[a-z0-9-]+:(debian|site|flathub)", p)]
        for i, pedido in enumerate(pedidos):
            nome = pedido.split(":")[0]
            if nome == "proton":
                dizer("Baixando o Proton", "Downloading Proton", 0.7)
                tentar("Proton", como_a_pessoa("windos-windows", "baixar", "cachyos"))
            elif nome in catalogo:
                titulo = catalogo[nome]["nome"]
                escrito = titulo if isinstance(titulo, str) else titulo["pt"]
                dizer(f"Instalando {escrito}", f"Installing {titulo if isinstance(titulo, str) else titulo['en']}", 0.65 + 0.2 * i / len(pedidos))
                if tentar(titulo, ["windos-aplicativos", "instalar", pedido]) and nome == "heroic" and (raiz / "usr/bin/windos-windows").exists():
                    try:
                        # Um Proton só no computador: o Heroic usa o mesmo do sistema.
                        dentro(*como_a_pessoa("windos-windows", "preparar", "heroic"))
                    except subprocess.CalledProcessError as e:
                        warning(f"windos: heroic: {por_que(e)}")
        # Quem vem da página do próprio projeto já entrou pelo pendrive. Aqui troca pela última versão, se der.
        for nome in (gs.value("windos_mais") or "").split():
            if any(o.get("projeto") for o in catalogo.get(nome, {}).get("origens", [])):
                try:
                    dizer(f"Instalando {catalogo[nome]['nome']}", f"Installing {catalogo[nome]['nome']}", 0.86)
                    dentro("windos-aplicativos", "instalar", nome)
                except subprocess.CalledProcessError as e:
                    warning(f"windos: {nome}: {por_que(e)}")
        dentro("apt-get", "-q", "clean")
    finally:
        subprocess.run(["umount", str(nomes)], check=False)
        if criado:
            nomes.unlink(missing_ok=True)
    return faltou


def como_a_pessoa(*comando):
    conta = gs.value("username")
    return ["runuser", "-u", conta, "--", "env", f"HOME=/home/{conta}", "XDG_RUNTIME_DIR=", *comando]


def trocar_ambiente(raiz, qual, tentar):
    """Põe o outro ambiente e, só se ele entrou inteiro, tira a Wind."""
    nome, entrada = AMBIENTES[qual]
    dizer(f"Instalando o {nome}", f"Installing {nome}", 0.55)
    achado = next(Path("/usr/share/windos/instalador/pacotes").glob(f"windos-{qual}_*.deb"))
    (raiz / "tmp" / achado.name).write_bytes(achado.read_bytes())
    if not tentar(nome, [*APT, "--no-install-recommends", "install", f"/tmp/{achado.name}"]):
        return
    # A Wind pergunta antes de sair, para ninguém ficar sem ambiente. Aqui o outro já está no lugar.
    aviso = raiz / "etc/wind/sem-aviso"
    aviso.parent.mkdir(parents=True, exist_ok=True)
    aviso.touch()
    try:
        # A tela de entrada nova passa a ser a escolhida antes: o greetd não aceita sair enquanto for ele.
        dentro("sh", "-c", 'echo "$1 shared/default-x-display-manager select $1" | debconf-set-selections && command -v "$1" > /etc/X11/default-display-manager', "-", entrada)
        dentro("apt-get", "-q", "-y", "purge", "windos-wind", "wind", "greetd", "windos-boas-vindas")
        dentro("apt-get", "-q", "-y", "--purge", "autoremove")
    except subprocess.CalledProcessError as e:
        warning(f"windos: a Wind não saiu: {por_que(e)}")
    finally:
        aviso.unlink(missing_ok=True)
    # Por último, porque o greetd leva embora ao sair a ligação que diz qual tela abrir.
    dentro("systemctl", "enable", "--force", entrada)


def reservar_swap(raiz):
    """O arquivo é feito pela Wind, a mesma que muda ou tira ele depois nas configurações. Devolve se deu certo."""
    try:
        quanto = int(json.loads(gs.value("windos_disco") or "{}").get("swap") or 0)
        if quanto:
            dentro("/usr/lib/wind/wind-sistema", "swap", str(quanto), "sem-ligar")
        return True
    except (ValueError, subprocess.CalledProcessError) as e:
        registro = raiz / "var/log/wind-sistema.log"
        warning(f"windos: sem swap no disco: {por_que(e)} {registro.read_text()[-1500:] if registro.exists() else ''}")
        return False


def entrar_direto(raiz, conta):
    aviso = "# Criado pelo instalador: entrar sem pedir a senha ao ligar. Apague para voltar a pedir.\n"
    def gravar(arquivo, texto):
        (raiz / arquivo).parent.mkdir(parents=True, exist_ok=True)
        (raiz / arquivo).write_text(aviso + texto)
    modelo = raiz / "usr/share/windos/login/greetd.toml"
    if modelo.exists():
        gravar("etc/windos/greetd.toml", modelo.read_text() + f'\n[initial_session]\ncommand = "wind-session"\nuser = "{conta}"\n')
        gravar("etc/systemd/system/greetd.service.d/zz-entrar-direto.conf", "[Service]\nExecStart=\nExecStart=greetd --config /etc/windos/greetd.toml\n")
    elif (raiz / "usr/bin/sddm").exists():
        gravar("etc/sddm.conf.d/entrar-direto.conf", f"[Autologin]\nUser={conta}\nSession=plasma\n")
    elif (raiz / "usr/sbin/lightdm").exists():
        gravar("etc/lightdm/lightdm.conf.d/entrar-direto.conf", f"[Seat:*]\nautologin-user={conta}\nautologin-session=cinnamon\n")


def sistema():
    raiz = Path(gs.value("rootMountPoint"))
    ingles = gs.value("windos_idioma") == "en"

    dizer("Preparando o sistema", "Setting up the system", 0.02)
    idioma = "en_US.UTF-8" if ingles else "pt_BR.UTF-8"
    (raiz / "etc/locale.conf").write_text(f"LANG={idioma}\n")

    layout, _, variante = (gs.value("windos_teclado") or "br ").partition(" ")
    if re.fullmatch(r"[a-z]{2,10}", layout) and re.fullmatch(r"[a-z0-9_-]{0,30}", variante):
        (raiz / "etc/default/keyboard").write_text(
            f'XKBMODEL="pc105"\nXKBLAYOUT="{layout}"\nXKBVARIANT="{variante}"\nXKBOPTIONS=""\nBACKSPACE="guess"\n')

    fuso = gs.value("windos_fuso") or "America/Sao_Paulo"
    if ".." not in fuso and (raiz / "usr/share/zoneinfo" / fuso).is_file():
        alvo = raiz / "etc/localtime"
        alvo.unlink(missing_ok=True)
        alvo.symlink_to(f"/usr/share/zoneinfo/{fuso}")
        (raiz / "etc/timezone").write_text(fuso + "\n")
    # O Windows guarda a hora local na placa-mãe. Com ele no mesmo computador, os dois precisam combinar.
    if tem_windows():
        (raiz / "etc/adjtime").write_text("0.0 0 0.0\n0\nLOCAL\n")
    libcalamares.job.setprogress(0.1)

    # O Wi-Fi conectado durante a instalação continua conectado depois.
    destino = raiz / "etc/NetworkManager/system-connections"
    for origem in ("/etc/NetworkManager/system-connections", "/run/NetworkManager/system-connections"):
        for f in Path(origem).glob("*.nmconnection"):
            if "type=wifi" in f.read_text(errors="replace"):
                shutil.copy(f, destino / f.name)
                os.chmod(destino / f.name, 0o600)

    # Antes dos aplicativos: com outro ambiente, a Wind sai logo depois e o swap fica.
    if not reservar_swap(raiz):
        gs.insert("windos_sem_swap", True)

    # O que foi desmarcado sai, com o que só ele usava.
    fora = set((gs.value("windos_fora") or "").split())
    catalogo = json.loads((raiz / "var/lib/windos/catalogo.json").read_text())
    pacotes = [p for n in fora if n in catalogo for o in catalogo[n]["origens"] if o["tipo"] != "flathub" for p in o.get("pacotes", [])]
    ficam = {p for n, a in catalogo.items() if n not in fora for o in a["origens"] if o["tipo"] != "flathub" for p in o.get("pacotes", [])}
    pacotes = [p for p in pacotes if p not in ficam]
    if pacotes:
        try:
            dentro("apt-get", "-q", "-y", "purge", *pacotes)
            dentro("apt-get", "-q", "-y", "--purge", "autoremove")
        except subprocess.CalledProcessError as e:
            # Sobrar um aplicativo não é motivo para perder a instalação.
            warning(f"windos: não consegui tirar {pacotes}: {e}")
    # A fonte do fabricante só fica com o aplicativo dele.
    def fontes(nomes):
        return {o["arquivo"] for n in nomes if n in catalogo for o in catalogo[n]["origens"] if o.get("arquivo")}
    for arquivo in fontes(fora) - fontes({n for n, a in catalogo.items() if a["marcado"]} - fora):
        (raiz / f"etc/apt/sources.list.d/{arquivo}.sources").unlink(missing_ok=True)
    libcalamares.job.setprogress(0.2)

    faltou = do_pendrive(raiz, catalogo)
    libcalamares.job.setprogress(0.4)
    if gs.value("windos_rede"):
        faltou += da_internet(raiz, catalogo)
    # A tela do fim diz o que não entrou.
    gs.insert("windos_faltou", ", ".join(x if isinstance(x, str) else x["en" if ingles else "pt"] for x in faltou))
    dizer("Terminando", "Finishing", 0.9)

    if gs.contains("autoLoginUser"):
        entrar_direto(raiz, gs.value("username"))

    dentro("update-initramfs", "-c", "-k", "all")
    libcalamares.job.setprogress(1.0)
    return None
