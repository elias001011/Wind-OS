"""Abre espaço no disco e cria as partições, do jeito que a pessoa escolheu na tela do disco."""
import json
import sys
from pathlib import Path

import libcalamares
from libcalamares.utils import debug

sys.path.insert(0, "/usr/share/windos/instalador")
import disco  # noqa: E402

gs = libcalamares.globalstorage
FRASES = {
    "conferir": ("Conferindo o disco", "Checking the disk", 0.05),
    "ensaio": ("Conferindo os arquivos que ficam no disco", "Checking the files that stay on the disk", 0.1),
    "diminuir": ("Diminuindo a partição escolhida. Não desligue o computador", "Making the chosen partition smaller. Do not turn off the computer", 0.3),
    "apagar": ("Apagando o que você escolheu", "Erasing what you chose", 0.3),
    "criar": ("Criando o espaço do Wind OS", "Creating the space for Wind OS", 0.8),
}


def ingles():
    return gs.value("windos_idioma") == "en"


def pretty_name():
    return "Preparing the disk" if ingles() else "Preparando o disco"


def dizer(texto):
    Path("/run/windos-instalador/passo").write_text(texto)


def avisar(passo):
    debug(f"windos: disco, {passo}")
    dizer(FRASES[passo][ingles()])
    libcalamares.job.setprogress(FRASES[passo][2])


def run():
    escolha = json.loads(gs.value("windos_disco"))
    try:
        partes = disco.preparar(escolha, avisar)
    except disco.Erro as e:
        debug(f"windos: {e}")
        return (e.en if ingles() else e.pt, e.detalhe)
    gs.insert("partitions", partes)
    efi = disco.uefi()
    gs.insert("firmwareType", "efi" if efi else "bios")
    if efi:
        gs.insert("efiSystemPartition", "/boot/efi")
    else:
        gs.insert("bootLoader", {"installPath": escolha["disco"]})
    dizer("Copying the system" if ingles() else "Copiando o sistema")
    return None
