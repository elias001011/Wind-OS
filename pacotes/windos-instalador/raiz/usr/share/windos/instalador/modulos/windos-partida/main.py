"""O GRUB. Com UEFI, a versão assinada, que liga com Secure Boot. Nunca troca o arquivo de partida de outro sistema."""
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import registro

import libcalamares
from libcalamares.utils import debug, target_env_process_output, warning

gs = libcalamares.globalstorage


def pretty_name():
    return "Preparando para ligar" if gs.value("windos_idioma") != "en" else "Setting up startup"


def dentro(*comando):
    registro.comando(*comando)
    debug("windos: " + " ".join(comando))
    target_env_process_output(["env", "DEBIAN_FRONTEND=noninteractive", "LC_ALL=C.UTF-8", *comando])


def guardar_recuperacao(raiz):
    """A imagem do pendrive, sem os programas a mais, fica ao lado do sistema: é a Recuperação do menu de ligar."""
    particao = next(p for p in gs.value("partitions") if p.get("mountPoint") == "/")
    if particao["fs"] != "btrfs":
        return
    topo = Path("/run/windos-topo")
    topo.mkdir(exist_ok=True)
    subprocess.run(["mount", "-t", "btrfs", "-o", "subvolid=5", particao["device"], str(topo)], check=True)
    try:
        if shutil.disk_usage(topo).free < 6e9:
            return
        pasta = topo / "@recuperacao/live"
        pasta.mkdir(parents=True, exist_ok=True)
        subprocess.run(["rsync", "-rt", "/run/live/medium/live/", f"{pasta}/"], check=True, capture_output=True, text=True)
        (raiz / "var/lib/windos").mkdir(parents=True, exist_ok=True)
        (raiz / "var/lib/windos/recuperacao").write_text(Path("/run/live/medium/.disk/info").read_text())
    except (OSError, subprocess.CalledProcessError) as e:
        # Falta a Recuperação, mas o sistema está inteiro.
        warning(f"windos: sem a recuperação no disco: {e}")
        shutil.rmtree(topo / "@recuperacao", ignore_errors=True)
    finally:
        subprocess.run(["umount", str(topo)])


def run():
    try:
        return partida()
    except (OSError, subprocess.CalledProcessError) as e:
        ingles = gs.value("windos_idioma") == "en"
        saida = (getattr(e, "output", None) or str(e)).strip()[-1500:]
        return ("The system was copied, but startup could not be set up" if ingles else "O sistema foi copiado, mas não consegui preparar a partida", saida)


def partida():
    raiz = Path(gs.value("rootMountPoint"))
    Path("/run/windos-instalador/passo").write_text(pretty_name())
    # Os pacotes do GRUB já entraram pelo windos-sistema, antes de atualizar.
    if gs.value("firmwareType") == "efi":
        pasta = gs.value("efiSystemPartition") or "/boot/efi"
        opcoes = ["--target=x86_64-efi", f"--efi-directory={pasta}", "--bootloader-id=debian", "--recheck"]
        reserva = raiz / pasta.lstrip("/") / "EFI"
        sozinho = not reserva.is_dir() or not any(d.name.lower() == "boot" for d in reserva.iterdir())
        # Algumas placas só procuram o arquivo de reserva. Se já existe um, é de outro sistema e fica como está.
        dentro("grub-install", *opcoes, *(["--force-extra-removable"] if sozinho else []))
    else:
        disco = (gs.value("bootLoader") or {}).get("installPath")
        if not disco:
            return ("Falta escolher onde pôr a partida", "Nenhum disco foi escolhido para o GRUB.")
        dentro("grub-install", "--target=i386-pc", "--recheck", disco)
    libcalamares.job.setprogress(0.3)
    guardar_recuperacao(raiz)
    libcalamares.job.setprogress(0.8)
    dentro("env", "LC_ALL=" + ("en_US.UTF-8" if gs.value("windos_idioma") == "en" else "pt_BR.UTF-8"), "update-grub")
    return None
