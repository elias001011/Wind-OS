"""Idioma, teclado, fuso, redes e aplicativos do sistema recém-copiado."""
import configparser
import json
import os
import re
import selectors
import shutil
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import registro

import libcalamares
from libcalamares.utils import debug, target_env_process_output, warning

gs = libcalamares.globalstorage


def pretty_name():
    return "Preparando o sistema" if gs.value("windos_idioma") != "en" else "Setting up the system"


PASTA = Path("/run/windos-instalador")


def dizer(pt, ingles, quanto, pular=False):
    # A tela da instalação lê daqui, pelo ajudante. A frase do Calamares só muda de um módulo para outro.
    novo = PASTA / "passo.novo"
    novo.write_text((ingles if gs.value("windos_idioma") == "en" else pt) + ("\npular" if pular else ""))
    novo.replace(PASTA / "passo")
    libcalamares.job.setprogress(quanto)


def dentro(*comando):
    """Roda no sistema novo, sem perguntas."""
    registro.comando(*comando)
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


def pacotes_da_partida(raiz):
    """O GRUB deste computador, do pendrive: o "grub-efi-amd64" e o "grub-pc" não cabem no mesmo sistema. Vem antes de
    atualizar, porque cada versão só aceita as outras peças do GRUB da mesma: depois, o do pendrive já não entraria."""
    pc = gs.value("firmwareType") != "efi"
    disco = (gs.value("bootLoader") or {}).get("installPath")
    if pc and disco:
        subprocess.run(["chroot", str(raiz), "debconf-set-selections"], input=f"grub-pc grub-pc/install_devices multiselect {disco}\n", text=True)
    pasta = Path("/usr/share/windos/instalador/pacotes")
    achados = [f for nome in ("grub-pc" if pc else "grub-efi-amd64", "windos-partida") for f in list(pasta.glob(f"{nome}_*.deb"))[:1]]
    for f in achados:
        shutil.copy(f, raiz / "tmp" / f.name)
    try:
        dentro("dpkg", "-i", *(f"/tmp/{f.name}" for f in achados))
    finally:
        for f in achados:
            (raiz / "tmp" / f.name).unlink()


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


# Com internet. Cada parte tenta sozinha, e primeiro baixa tudo para só depois instalar: se a conexão cair ou a pessoa
# pular no meio, o sistema do pendrive continua inteiro.

AMBIENTES = {"kde": ("KDE Plasma", "sddm"), "cinnamon": ("Cinnamon", "lightdm"),
             "xfce": ("Xfce", "lightdm"), "gnome": ("GNOME", "gdm3")}
APT = ["apt-get", "-q", "-y", "-o", "Dpkg::Options::=--force-confold", "-o", "Acquire::Retries=2", "-o", "Acquire::http::Timeout=20", "-o", "Acquire::https::Timeout=20"]
# Sem conexão por este tempo, em segundos, a instalação segue sem ela.
CAIU = 40


class SemRede(Exception):
    """A conexão caiu, ou a pessoa quis seguir sem baixar. O resto do que viria da internet nem tenta."""


def ha_rede():
    try:
        socket.create_connection(("deb.debian.org", 443), 8).close()
        return True
    except OSError:
        return False


def na_sessao(sessao):
    """Nomes dos programas que rodam agora na sessão do comando."""
    nomes = set()
    for f in Path("/proc").glob("[0-9]*/stat"):
        try:
            nome, _, resto = f.read_text().partition("(")[2].rpartition(")")
        except OSError:
            continue
        if int(resto.split()[3]) == sessao:
            nomes.add(nome)
    return nomes


def so_baixa(comando, nomes=frozenset()):
    """O apt só para quando a própria finalidade garante que ele não instala. Os outros baixam sozinhos (Flatpak, SDK, Proton)
    e podem parar enquanto não houver apt ou dpkg trabalhando por eles."""
    if comando and comando[0] == "apt-get":
        return "--download-only" in comando or comando[-1] == "update"
    return bool(comando) and not nomes & {"apt-get", "dpkg"}


def da_rede(raiz, pt, ingles, de, ate, *comando):
    """Roda no sistema novo algo que baixa, dizendo quanto falta. A pessoa pode pular, e uma conexão que caiu não prende nada."""
    if (PASTA / "pular").exists():
        raise SemRede
    dizer(pt, ingles, de, pular=True)
    registro.comando(*comando)
    p = subprocess.Popen(["chroot", str(raiz), "env", "DEBIAN_FRONTEND=noninteractive", "LC_ALL=C.UTF-8", *comando],
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    os.set_blocking(p.stdout.fileno(), False)
    olho = selectors.DefaultSelector()
    olho.register(p.stdout, selectors.EVENT_READ)
    saida, resto, total, ultimo = [], b"", "", ""
    andou = boa = sondou = time.monotonic()
    interrompido = False
    parar = False
    while True:
        if olho.select(0.5):
            pedaco = p.stdout.read()
            if pedaco == b"":
                break
            *linhas, resto = (resto + (pedaco or b"")).split(b"\n")
            for linha in (l.decode(errors="replace") for l in linhas):
                if m := re.match(r"dlstatus:\d+:([\d.]+):", linha):
                    if m[1] != ultimo:
                        ultimo, andou = m[1], time.monotonic()
                        boa = andou
                        parte = min(float(m[1]), 100)
                        dizer(f"{pt}, {parte:.0f}%" + (f" de {total}" if total else ""), f"{ingles}, {parte:.0f}%" + (f" of {total}" if total else ""),
                              de + (ate - de) * parte / 100, pular=True)
                    continue
                saida.append(linha)
                if m := re.match(r"Need to get (?:[\d.,]+ \S+/)?([\d.,]+ \S+) of archives", linha):
                    total = m[1].replace(",", "")
        if not parar:
            # Só pergunta pela rede quando nada anda há um tempo.
            agora = time.monotonic()
            if agora - max(andou, sondou) > 10:
                sondou = agora
                if ha_rede():
                    boa = time.monotonic()
            parar = (PASTA / "pular").exists() or time.monotonic() - boa > CAIU
        if parar and so_baixa(comando, na_sessao(p.pid)):
            warning(f"windos: parei de baixar: {pt}")
            interrompido = True
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            break
    olho.close()
    p.stdout.close()
    try:
        r = p.wait(timeout=10 if interrompido else None)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        r = p.wait()
    dizer(pt, ingles, de)
    texto = "\n".join(saida)
    debug(f"windos: {' '.join(comando[-3:])}: {r}: {texto[-600:]}")
    if interrompido:
        raise SemRede
    if r:
        if parar or not ha_rede():
            raise SemRede
        raise subprocess.CalledProcessError(r, comando, texto)


def do_apt(raiz, baixando, instalando, de, ate, *pedido):
    """Baixa tudo e só então instala, já sem precisar da rede."""
    meio = de + (ate - de) * 0.6
    da_rede(raiz, *baixando, de, meio, *APT, "--download-only", "-o", "APT::Status-Fd=1", *pedido)
    dizer(*instalando, meio)
    dentro(*APT, "--no-download", *pedido)


def ler_fontes(raiz):
    pt, ingles = "Procurando as versões mais recentes", "Looking for the latest versions"
    comando = ["apt-get", "-q", *APT[3:], "-o", "APT::Update::Error-Mode=any", "update"]

    def ler():
        da_rede(raiz, pt, ingles, 0.4, 0.42, *comando)
        # O apt chama de sucesso até o que não conseguiu ler. O pendrive não traz as listas: se a do Debian não está aqui, não veio.
        if not list((raiz / "var/lib/apt/lists").glob("*_debian_dists_testing_*Release")):
            raise SemRede
    try:
        return ler()
    except subprocess.CalledProcessError as e:
        warning(f"windos: as fontes: {por_que(e)}")
    # As versões novas da Wind e do Wind OS vêm de outro lugar. Se só ele falhou, o resto não precisa esperar.
    fora = raiz / "tmp/fontes-nossas"
    fora.mkdir(exist_ok=True)
    nossas = [f for f in (raiz / "etc/apt/sources.list.d").glob("wind*.sources") if f.name in ("wind.sources", "windos.sources")]
    for f in nossas:
        shutil.move(f, fora / f.name)
    try:
        ler()
    finally:
        for f in nossas:
            shutil.move(fora / f.name, f)


def da_internet(raiz, catalogo):
    """Devolve o que não entrou. Cada passo é um nome, para dizer no fim se faltar, e o que fazer."""
    passos, faltou = [], []
    NOVAS = "as versões mais recentes"
    if gs.value("windos_atualizar"):
        passos.append((NOVAS, lambda: do_apt(raiz, ("Baixando as versões mais recentes", "Downloading the latest versions"),
                                             ("Instalando as versões mais recentes", "Installing the latest versions"), 0.42, 0.55, "full-upgrade")))
    if gs.value("windos_nvidia"):
        passos.append(({"pt": "driver da NVIDIA", "en": "NVIDIA driver"},
                       lambda: do_apt(raiz, ("Baixando o driver da NVIDIA", "Downloading the NVIDIA driver"), ("Instalando o driver da NVIDIA", "Installing the NVIDIA driver"),
                                      0.55, 0.6, "--no-install-recommends", "install", "linux-headers-amd64", "nvidia-driver")))
    ambiente = gs.value("windos_ambiente")
    if ambiente in AMBIENTES:
        passos.append((AMBIENTES[ambiente][0], lambda: trocar_ambiente(raiz, ambiente)))
    pedidos = [p for p in (gs.value("windos_online") or "").split() if re.fullmatch(r"[a-z0-9-]+:(debian|site|flathub)", p)]
    for i, pedido in enumerate(pedidos):
        nome, de = pedido.split(":")[0], 0.68 + 0.18 * i / len(pedidos)
        if nome == "proton":
            passos.append(("Proton", lambda de=de: da_rede(raiz, "Baixando o Proton", "Downloading Proton", de, de, *como_a_pessoa("windos-windows", "baixar", "cachyos"))))
        elif nome in catalogo:
            passos.append((catalogo[nome]["nome"], lambda nome=nome, pedido=pedido, de=de: aplicativo(raiz, catalogo[nome]["nome"], nome, pedido, de)))
    # Quem vem da página do próprio projeto já entrou pelo pendrive. Aqui troca pela última versão, se der.
    for nome in (gs.value("windos_mais") or "").split():
        if gs.value("windos_atualizar") and any(o.get("projeto") for o in catalogo.get(nome, {}).get("origens", [])):
            passos.append(("", lambda nome=nome: aplicativo(raiz, catalogo[nome]["nome"], nome, nome, 0.86)))
    if not passos:
        return []

    # Os nomes da internet se acham com o que o pendrive já usa.
    nomes, criado = raiz / "etc/resolv.conf", False
    if not nomes.exists():
        nomes.unlink(missing_ok=True)
        nomes.touch()
        criado = True
    subprocess.run(["mount", "--bind", "/etc/resolv.conf", str(nomes)], check=False)
    rede = True
    try:
        try:
            ler_fontes(raiz)
        except (SemRede, subprocess.CalledProcessError) as e:
            warning(f"windos: sem a internet: {por_que(e)}")
            rede = False
        for titulo, fazer in passos:
            try:
                if not rede:
                    raise SemRede
                fazer()
            except SemRede:
                rede = False
                faltou.append(titulo)
            except subprocess.CalledProcessError as e:
                warning(f"windos: {titulo}: {por_que(e)}")
                faltou.append(titulo)
        dentro("apt-get", "-q", "clean")
    finally:
        subprocess.run(["umount", str(nomes)], check=False)
        if criado:
            nomes.unlink(missing_ok=True)
    if NOVAS in faltou:
        gs.insert("windos_sem_novas", True)
    return [f for f in faltou if f and f != NOVAS]


def conferir_mangohud(raiz, faltou):
    """O retorno da instalação não é a confirmação de que os dois pacotes entraram."""
    if "mangohud:debian" not in (gs.value("windos_online") or "").split():
        return faltou

    def instalado(pacote):
        r = subprocess.run(["dpkg-query", f"--admindir={raiz}/var/lib/dpkg", "-W",
                            "-f", "${db:Status-Status}", pacote], capture_output=True, text=True)
        return r.returncode == 0 and r.stdout.strip() == "installed"

    # O de 64 bits pode funcionar mesmo se faltar o das aplicações de 32 bits.
    faltou = [n for n in faltou if n != "MangoHud"]
    if not instalado("mangohud:amd64"):
        warning("windos: MangoHud selecionado, mas o pacote amd64 não está instalado")
        faltou.append("MangoHud")
    elif not instalado("mangohud:i386"):
        warning("windos: MangoHud selecionado, mas o suporte i386 não está instalado")
        faltou.append({"pt": "MangoHud (suporte a 32 bits)", "en": "MangoHud (32-bit support)"})
    return faltou


def aplicativo(raiz, titulo, nome, pedido, de):
    pt, ingles = (titulo, titulo) if isinstance(titulo, str) else (titulo["pt"], titulo["en"])
    da_rede(raiz, f"Baixando e instalando {pt}", f"Downloading and installing {ingles}", de, de, "windos-aplicativos", "instalar", "--usuario", gs.value("username"), pedido)
    if nome == "heroic" and (raiz / "usr/bin/windos-windows").exists():
        try:
            # Um Proton só no computador: o Heroic usa o mesmo do sistema.
            dentro(*como_a_pessoa("windos-windows", "preparar", "heroic"))
        except subprocess.CalledProcessError as e:
            warning(f"windos: heroic: {por_que(e)}")


def como_a_pessoa(*comando):
    conta = gs.value("username")
    return ["runuser", "-u", conta, "--", "env", f"HOME=/home/{conta}", "XDG_RUNTIME_DIR=", *comando]


def trocar_ambiente(raiz, qual):
    """Põe o outro ambiente e, só se ele entrou inteiro, tira a Wind."""
    nome, entrada = AMBIENTES[qual]
    achado = next(Path("/usr/share/windos/instalador/pacotes").glob(f"windos-{qual}_*.deb"))
    (raiz / "tmp" / achado.name).write_bytes(achado.read_bytes())
    # O do pendrive serve, mas se o repositório tiver o pacote, vem a versão de lá.
    la = subprocess.run(["chroot", str(raiz), "apt-cache", "show", f"windos-{qual}"], capture_output=True).returncode == 0
    # Escolhe a tela de entrada antes que os pacotes de GNOME, KDE ou Xfce
    # perguntem ao debconf. Não desliga a Wind antes de tudo entrar.
    dentro("sh", "-c", 'printf "%s shared/default-x-display-manager select %s\\n" "$1" "$1" | debconf-set-selections', "-", entrada)
    try:
        do_apt(raiz, (f"Baixando o {nome}", f"Downloading {nome}"), (f"Instalando o {nome}", f"Installing {nome}"), 0.6, 0.68,
               "--no-install-recommends", "install", f"windos-{qual}" if la else f"/tmp/{achado.name}")
    except (SemRede, subprocess.CalledProcessError):
        # Um pacote incompleto pode ter trocado o link da tela de entrada.
        # Deixa a sessão que já funciona escolhida até a próxima tentativa.
        dentro("systemctl", "enable", "--force", "greetd")
        raise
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
    dentro("systemctl", "enable", "--force", "gdm" if entrada == "gdm3" else entrada)


def reservar_swap(raiz):
    """O arquivo é feito pela Wind, a mesma que muda ou tira ele depois nas configurações. Devolve se deu certo."""
    try:
        escolha = gs.value("windos_disco")
        quanto = int(json.loads(escolha).get("swap") or 0) if escolha else int(gs.value("windos_swap_manual") or 0)
        if quanto not in (0, 2, 4, 8, 16, 32):
            return False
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
    elif (raiz / "usr/sbin/gdm3").exists():
        # O arquivo vem do próprio gdm3. Mantém as outras opções que ele põe lá.
        caminho = raiz / "etc/gdm3/daemon.conf"
        conf = configparser.ConfigParser(interpolation=None)
        conf.optionxform = str
        conf.read(caminho)
        if not conf.has_section("daemon"):
            conf.add_section("daemon")
        conf.set("daemon", "AutomaticLoginEnable", "True")
        conf.set("daemon", "AutomaticLogin", conta)
        with caminho.open("w") as f:
            conf.write(f)
    elif (raiz / "usr/sbin/lightdm").exists():
        sessao = "xfce" if gs.value("windos_ambiente") == "xfce" else "cinnamon"
        gravar("etc/lightdm/lightdm.conf.d/entrar-direto.conf", f"[Seat:*]\nautologin-user={conta}\nautologin-session={sessao}\n")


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

    catalogo = json.loads((raiz / "var/lib/windos/catalogo.json").read_text())
    pacotes_da_partida(raiz)
    faltou = do_pendrive(raiz, catalogo)

    # O que foi desmarcado sai, com o que só ele usava. Depois dos programas a mais: eles contam com peças que já estão
    # no sistema, e o pendrive não leva outra cópia delas.
    fora = set((gs.value("windos_fora") or "").split())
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
    libcalamares.job.setprogress(0.4)

    if gs.value("windos_rede"):
        faltou += da_internet(raiz, catalogo)
    faltou = conferir_mangohud(raiz, faltou)
    # A tela do fim diz o que não entrou.
    gs.insert("windos_faltou", ", ".join(x if isinstance(x, str) else x["en" if ingles else "pt"] for x in faltou))
    dizer("Terminando", "Finishing", 0.9)

    if gs.contains("autoLoginUser"):
        entrar_direto(raiz, gs.value("username"))

    dentro("update-initramfs", "-c", "-k", "all")
    libcalamares.job.setprogress(1.0)
    return None
