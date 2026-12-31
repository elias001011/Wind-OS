"""Registro enxuto dos comandos da instalação, sem senhas, argumentos secretos ou saída arbitrária.

Não é o log inteiro do Calamares: esse pode conter dados da conta ou informações de outros módulos.
"""
import os
import re
import shlex
import stat
from pathlib import Path

PASTA = Path("/run/windos-instalador")
ARQUIVO = "comandos.log"
LIMITE = 24 * 1024
CALAMARES = Path("/root/.cache/calamares/session.log")
# Only these executable names are shown from native jobs. Never show their
# arguments, command output, login data, or arbitrary diagnostic messages.
NATIVOS = frozenset(("mount", "umount", "rsync", "unsquashfs", "udevadm", "sync",
                     "parted", "sfdisk", "mkfs.btrfs", "mkfs.ext4", "mkfs.fat", "mkswap",
                     "swapon", "swapoff", "blkid", "wipefs", "partprobe"))
LINHA_NATIVA = re.compile(r'^\d{4}-\d{2}-\d{2} - (\d{2}:\d{2}:\d{2}) \[\d+\]:\s+\.\. Running QList\("([a-z0-9.-]+)"(?:,|\))')


def privada():
    try:
        s = PASTA.stat()
        return s.st_uid == 0 and not s.st_mode & (stat.S_IRWXG | stat.S_IRWXO)
    except OSError:
        return False


def comando(*args):
    """Somente chamadas dos módulos do Wind, nunca a entrada que vai pelo stdin."""
    if not args or not privada():
        return
    try:
        fd = os.open(PASTA / ARQUIVO, os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "a", encoding="utf-8") as f:
            linha = "".join(c if c.isprintable() else " " for c in shlex.join(map(str, args)))
            f.write("$ " + linha[:1800] + "\n")
    except OSError:
        pass  # A falha do registro não pode abortar a instalação.


def ler():
    if not privada():
        return ""
    try:
        fd = os.open(PASTA / ARQUIVO, os.O_RDONLY | os.O_NOFOLLOW)
        with os.fdopen(fd, "rb") as f:
            tamanho = f.seek(0, os.SEEK_END)
            f.seek(max(0, tamanho - LIMITE))
            texto = f.read(LIMITE).decode("utf-8", errors="replace")
            return texto.split("\n", 1)[-1] if tamanho > LIMITE else texto
    except OSError:
        return ""

def comandos_nativos(texto):
    """Convert only known native command headers into non-sensitive summaries."""
    result = []
    for linha in texto.splitlines():
        m = LINHA_NATIVA.match(linha)
        if not m or m[2] not in NATIVOS:
            continue
        item = f"{m[1]}  Calamares: $ {m[2]} …"
        if not result or result[-1] != item:
            result.append(item)
    return "\n".join(result[-100:]) + ("\n" if result else "")


def ler_nativos():
    if not privada():
        return ""
    try:
        fd = os.open(CALAMARES, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
        with os.fdopen(fd, "rb") as f:
            st = os.fstat(f.fileno())
            if st.st_uid != 0 or not stat.S_ISREG(st.st_mode):
                return ""
            f.seek(max(0, st.st_size - 64 * 1024))
            texto = f.read(64 * 1024).decode("utf-8", errors="replace")
        return comandos_nativos(texto)
    except OSError:
        return ""


def ler_comandos():
    """The last native partition/copy commands plus safe Wind module commands."""
    return (ler_nativos() + ler())[-LIMITE:]
