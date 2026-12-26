#!/usr/bin/python3 -I
"""Estraga pedaços da parte de controle do disco e confere que o app dá erro ou segue, sem cair nem travar.

  estragar.py PROGRAMA IMAGEM [VEZES]
"""
import os, random, shutil, subprocess, sys, tempfile

prog, img, vezes = sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 60
t = tempfile.mkdtemp()
b = open(img, "rb")
comeco = b.read(70000)
if comeco[3:7] == b"NTFS":
    cluster = int.from_bytes(comeco[11:13], "little") * comeco[13]
    mft = int.from_bytes(comeco[48:56], "little") * cluster
    onde_mexer = lambda r: mft + r.randrange(0, 3400 * 1024) if r.random() < 0.97 else r.randrange(0, 512)
elif comeco[65536 + 64:65536 + 72] == b"_BHRfS_M":
    # Os índices do Btrfs: blocos de 16 KB com a marca deste disco. A soma de cada um não é conferida, para ir mais fundo.
    os.environ["SEM_SOMA"] = "1"
    disco, nos, at = comeco[65536 + 32:65536 + 48], [], 1 << 20
    for at in range(1 << 20, os.path.getsize(img), 16384):
        b.seek(at + 32)
        if b.read(16) == disco: nos.append(at)
    onde_mexer = lambda r: r.choice(nos) + r.choice([r.randrange(96, 700), r.randrange(96, 16384)]) if r.random() < 0.97 else 65536 + r.randrange(0, 4096)
else:
    # No ext4 os índices ficam no começo.
    onde_mexer = lambda r: r.randrange(0, 12 << 20) if r.random() < 0.97 else 1024 + r.randrange(0, 1024)
ruins, contas = [], {}
for vez in [int(os.environ["VEZ"])] if "VEZ" in os.environ else range(vezes):
    r = random.Random(vez)
    copia = f"{t}/disco"
    subprocess.run(["cp", "--sparse=always", img, copia], check=True)
    with open(copia, "r+b") as f:
        for _ in range(r.choice([1, 5, 40, 400])):
            f.seek(onde_mexer(r)); f.write(bytes([r.choice([0, 1, 0x7f, 0x80, 0xff, r.randrange(256)])] * r.choice([1, 2, 4, 8])))
    para = f"{t}/para"
    shutil.rmtree(para, ignore_errors=True)
    try:
        p = subprocess.run([prog, "--imagem", para, copia], capture_output=True, text=True, timeout=int(os.environ.get("TEMPO", 60)))
        fim = "ok" if p.returncode == 0 and "salvou" in p.stdout else "erro avisado" if p.returncode == 0 else f"caiu {p.returncode}"
        if p.returncode: ruins.append((vez, p.stderr[-600:]))
    except subprocess.TimeoutExpired:
        fim = "travou"; ruins.append((vez, fim))
    contas[fim] = contas.get(fim, 0) + 1
if not os.environ.get("GUARDAR"): shutil.rmtree(t)
print(contas)
for r in ruins[:5]: print(*r)
sys.exit(bool(ruins))
