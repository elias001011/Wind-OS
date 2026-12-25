#!/usr/bin/python3 -I
"""Estraga pedaços da parte de controle do disco e confere que o app dá erro ou segue, sem cair nem travar.

  estragar.py PROGRAMA IMAGEM [VEZES]
"""
import os, random, shutil, subprocess, sys, tempfile

prog, img, vezes = sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 60
t = tempfile.mkdtemp()
b = open(img, "rb")
b.seek(0); boot = b.read(512)
cluster = int.from_bytes(boot[11:13], "little") * boot[13]
mft = int.from_bytes(boot[48:56], "little") * cluster
ruins, contas = [], {}
for vez in range(vezes):
    r = random.Random(vez)
    copia = f"{t}/disco"
    subprocess.run(["cp", "--sparse=always", img, copia], check=True)
    with open(copia, "r+b") as f:
        for _ in range(r.choice([1, 5, 40, 400])):
            onde = mft + r.randrange(0, 3400 * 1024) if r.random() < 0.97 else r.randrange(0, 512)
            f.seek(onde); f.write(bytes([r.choice([0, 1, 0x7f, 0x80, 0xff, r.randrange(256)])] * r.choice([1, 2, 4, 8])))
    para = f"{t}/para"
    shutil.rmtree(para, ignore_errors=True)
    try:
        p = subprocess.run([prog, "--imagem", copia, para], capture_output=True, text=True, timeout=60)
        fim = "ok" if p.returncode == 0 and "salvou" in p.stdout else "erro avisado" if p.returncode == 0 else f"caiu {p.returncode}"
        if p.returncode: ruins.append((vez, p.stderr[-600:]))
    except subprocess.TimeoutExpired:
        fim = "travou"; ruins.append((vez, fim))
    contas[fim] = contas.get(fim, 0) + 1
shutil.rmtree(t)
print(contas)
for r in ruins[:5]: print(*r)
sys.exit(bool(ruins))
