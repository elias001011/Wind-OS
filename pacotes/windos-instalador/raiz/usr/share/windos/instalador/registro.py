"""Registro enxuto dos comandos da instalação, sem senhas, argumentos secretos ou saída arbitrária.

Não é o log inteiro do Calamares: esse pode conter dados da conta ou informações de outros módulos.
"""
import os
import shlex
import stat
from pathlib import Path

PASTA = Path("/run/windos-instalador")
ARQUIVO = "comandos.log"
LIMITE = 24 * 1024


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
