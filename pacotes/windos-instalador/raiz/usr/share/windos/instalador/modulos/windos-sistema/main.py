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


def sistema():
    raiz = Path(gs.value("rootMountPoint"))
    ingles = gs.value("windos_idioma") == "en"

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
        return {o["arquivo"] for n in nomes if n in catalogo for o in catalogo[n]["origens"] if o["tipo"] == "site"}
    for arquivo in fontes(fora) - fontes({n for n, a in catalogo.items() if a["marcado"]} - fora):
        (raiz / f"etc/apt/sources.list.d/{arquivo}.sources").unlink(missing_ok=True)
    libcalamares.job.setprogress(0.2)

    # O que foi marcado a mais, dos pacotes do pendrive. Também não derruba a instalação: a tela do fim diz o que faltou.
    mais = [n for n in (gs.value("windos_mais") or "").split() if n in catalogo]
    if mais:
        pasta = raiz / "run/windos-pacotes"
        pasta.mkdir(parents=True, exist_ok=True)
        subprocess.run(["mount", "--bind", "/run/live/medium/pacotes", str(pasta)], check=True)
        try:
            dentro("windos-aplicativos", "instalar", "--pendrive", "/run/windos-pacotes", *(f"{n}:debian" for n in mais))
        except subprocess.CalledProcessError as e:
            warning(f"windos: não consegui instalar {mais}: {(getattr(e, 'output', None) or str(e))[-1500:]}")
            tem = subprocess.run(["dpkg-query", f"--admindir={raiz}/var/lib/dpkg", "-W", "-f", "${Package} ${db:Status-Status}\n"], capture_output=True, text=True).stdout.split("\n")
            faltou = [catalogo[n]["nome"] for n in mais if any(f"{p} installed" not in tem for o in catalogo[n]["origens"][:1] for p in o.get("pacotes", []))]
            gs.insert("windos_faltou", ", ".join(x if isinstance(x, str) else x["en" if ingles else "pt"] for x in faltou))
        finally:
            subprocess.run(["umount", str(pasta)])
    libcalamares.job.setprogress(0.7)

    if gs.contains("autoLoginUser"):
        pasta = raiz / "etc/windos"
        pasta.mkdir(exist_ok=True)
        modelo = (raiz / "usr/share/windos/login/greetd.toml").read_text()
        (pasta / "greetd.toml").write_text(modelo + f'\n[initial_session]\ncommand = "wind-session"\nuser = "{gs.value("username")}"\n')
        servico = raiz / "etc/systemd/system/greetd.service.d"
        servico.mkdir(parents=True, exist_ok=True)
        (servico / "zz-entrar-direto.conf").write_text("# Criado pelo instalador: entrar sem pedir a senha ao ligar. Apague para voltar a pedir.\n"
                                                   "[Service]\nExecStart=\nExecStart=greetd --config /etc/windos/greetd.toml\n")

    dentro("update-initramfs", "-c", "-k", "all")
    libcalamares.job.setprogress(1.0)
    return None
