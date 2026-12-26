#!/usr/bin/env python3
"""Confere se cada código de dados/equivalentes.txt existe no Flathub. Baixa a lista pública de lá (12 MB)."""
import gzip, pathlib, sys, urllib.request
import xml.etree.ElementTree as xml

URL = "https://dl.flathub.org/repo/appstream/x86_64/appstream.xml.gz"
lista = pathlib.Path(sys.argv[1]).read_bytes() if len(sys.argv) > 1 else urllib.request.urlopen(URL, timeout=60).read()
nomes = {c.findtext("id") or "" for c in xml.fromstring(gzip.decompress(lista))}
nomes |= {n.removesuffix(".desktop") for n in nomes}
# Vêm do Debian, e não do Flathub.
debian = {"org.gnome.DiskUtility"}
faltam = 0
for linha in (pathlib.Path(__file__).parent.parent / "dados/equivalentes.txt").read_text().splitlines():
    if not linha.strip() or linha.startswith("#"):
        continue
    partes = [p.strip() for p in linha.split("|")]
    assert len(partes) in (4, 5) and partes[1] in ("igual", "parecido"), linha
    if partes[3] not in nomes and partes[3] not in debian:
        faltam += 1
        print("não existe:", partes[2], partes[3])
print(f"{len(nomes)} aplicativos no Flathub, {faltam} códigos errados")
sys.exit(bool(faltam))
