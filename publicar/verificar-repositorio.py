#!/usr/bin/env python3
"""Confere .debs já baixados pela mesma cadeia que o apt usa: chave, InRelease, índice e arquivo.

Uso: python3 publicar/verificar-repositorio.py <pasta da release> <chave pública>
Não baixa nada e não usa o chaveiro de quem está publicando.
"""
import gzip
import hashlib
import re
import subprocess
import sys
import tempfile
from pathlib import Path


class Erro(Exception):
    pass


def conferir_arquivo(pasta, nome, tamanho, soma):
    if not re.fullmatch(r"[A-Za-z0-9._-]+", nome) or nome in (".", ".."):
        raise Erro(f"Nome inválido no índice: {nome}")
    arquivo = pasta / nome
    if arquivo.is_symlink() or not arquivo.is_file() or arquivo.stat().st_size != tamanho:
        raise Erro(f"Arquivo ausente ou com tamanho errado: {nome}")
    with arquivo.open("rb") as f:
        achada = hashlib.file_digest(f, "sha256").hexdigest()
    if achada != soma.lower():
        raise Erro(f"SHA256 não confere: {nome}")


def verificar(pasta, chave):
    with tempfile.TemporaryDirectory(prefix="wind-verificar-") as t:
        raiz = Path(t)
        gpg = ["gpg", "--homedir", t, "--batch", "--no-autostart", "--no-auto-key-retrieve"]
        chaveiro = raiz / "publica.gpg"
        r = subprocess.run([*gpg, "--dearmor", "--output", str(chaveiro), str(chave)], capture_output=True, text=True)
        if r.returncode:
            raise Erro("Não consegui ler a chave pública: " + r.stderr.strip())
        release = raiz / "Release"
        r = subprocess.run([*gpg, "--no-default-keyring", "--keyring", str(chaveiro), "--trust-model", "always",
                            "--status-fd", "1", "--output", str(release),
                            "--decrypt", str(pasta / "InRelease")], capture_output=True, text=True)
        if (r.returncode or "[GNUPG:] VALIDSIG " not in r.stdout or
                re.search(r"\[GNUPG:\] (?:BADSIG|ERRSIG|EXPSIG|EXPKEYSIG|REVKEYSIG|NO_PUBKEY)\b", r.stdout)):
            raise Erro("A assinatura do InRelease não confere com a chave do Wind.")
        texto = release.read_text()
    secao = re.search(r"^SHA256:\s*\n((?:[ \t].*\n?)+)", texto, re.M)
    if not secao:
        raise Erro("InRelease não traz um índice SHA256.")
    indices = re.findall(r"^[ \t]+([0-9a-fA-F]{64})[ \t]+(\d+)[ \t]+Packages\.gz[ \t]*$", secao[1], re.M)
    if len(indices) != 1:
        raise Erro("InRelease não identifica unicamente Packages.gz.")
    soma, tamanho = indices[0]
    conferir_arquivo(pasta, "Packages.gz", int(tamanho), soma)

    with gzip.open(pasta / "Packages.gz", "rt", encoding="utf-8") as f:
        indice = f.read()
    esperados = set()
    for bloco in re.split(r"\n\s*\n", indice.strip()):
        campos = {}
        for linha in bloco.splitlines():
            if linha.startswith(("Filename:", "Size:", "SHA256:")):
                nome, valor = linha.split(":", 1)
                if nome in campos:
                    raise Erro(f"Campo repetido no índice: {nome}")
                campos[nome] = valor.strip()
        try:
            nome, tamanho, soma = campos["Filename"], int(campos["Size"]), campos["SHA256"]
        except (KeyError, ValueError) as e:
            raise Erro("Pacote sem nome, tamanho ou soma no índice.") from e
        if not re.fullmatch(r"[0-9a-fA-F]{64}", soma) or not nome.endswith(".deb") or nome in esperados:
            raise Erro(f"Pacote inválido ou repetido no índice: {nome}")
        conferir_arquivo(pasta, nome, tamanho, soma)
        esperados.add(nome)
    if not esperados or {p.name for p in pasta.glob("*.deb")} != esperados:
        raise Erro("Os pacotes baixados não são exatamente os que estão no índice assinado.")
    return len(esperados)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Uso: verificar-repositorio.py PASTA CHAVE-PUBLICA")
    try:
        quantos = verificar(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
    except (Erro, OSError, ValueError, subprocess.SubprocessError) as e:
        sys.exit(str(e))
    print(f"{quantos} pacotes conferem com o repositório assinado.")
