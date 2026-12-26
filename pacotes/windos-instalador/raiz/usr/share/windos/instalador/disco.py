"""Os discos do computador: o que tem em cada um, onde o Wind OS cabe, e como abrir espaço para ele.

"olhar" não muda nada e é o que a tela do disco mostra. "preparar" faz o que a pessoa confirmou no resumo, e antes confere
que o disco continua igual ao que ela viu.
"""
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

MIB = 1 << 20
GB = 10**9
MINIMO = 25 * GB  # para o Wind OS
FOLGA = 15 * GB  # o que sobra livre no Windows, no mínimo
ESP = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
RAIZ = "4f68bce3-e8cd-4db1-96e7-fbcaf984b709"  # "Linux root (x86-64)"


class Erro(Exception):
    """Algo que impede de seguir, já em palavras para a pessoa: (português, inglês)."""

    def __init__(self, pt, en, detalhe=""):
        super().__init__(detalhe or pt)
        self.pt, self.en, self.detalhe = pt, en, detalhe


def rodar(*comando, entrada=None, limite=60):
    try:
        return subprocess.run(comando, capture_output=True, text=True, input=entrada, timeout=limite, env=os.environ | {"LC_ALL": "C.UTF-8"})
    except (OSError, subprocess.TimeoutExpired) as e:
        return subprocess.CompletedProcess(comando, 1, "", str(e))


def uefi():
    return Path("/sys/firmware/efi").exists()


def tabela(disco):
    """As partições na ordem do disco, com tudo em bytes, e os espaços vazios entre elas."""
    r = rodar("sfdisk", "--json", disco)
    if r.returncode:
        return None
    t = json.loads(r.stdout)["partitiontable"]
    setor = t.get("sectorsize", 512)
    partes = [{"dev": p["node"], "inicio": p["start"] * setor, "tamanho": p["size"] * setor, "tipo": str(p.get("type", "")).lower(), "uuid": p.get("uuid", "").lower()}
              for p in t.get("partitions", [])]
    partes.sort(key=lambda p: p["inicio"])
    primeiro = max(t.get("firstlba", 2048) * setor, MIB)
    ultimo = (t["lastlba"] + 1) * setor if "lastlba" in t else int(rodar("blockdev", "--getsize64", disco).stdout or 0)
    vazios, aqui = [], primeiro
    for p in partes:
        vazios.append((aqui, p["inicio"]))
        aqui = max(aqui, p["inicio"] + p["tamanho"])
    vazios.append((aqui, ultimo))
    # Tudo começa em um múltiplo de 1 MiB, como o Windows faz.
    vazios = [(-(-a // MIB) * MIB, b // MIB * MIB) for a, b in vazios]
    return {"tipo": t["label"], "id": t.get("id", ""), "partes": partes, "vazios": [(a, b - a) for a, b in vazios if b - a >= MIB]}


def ver_ntfs(dev):
    """O que há em uma partição do Windows, sem escrever nada nela."""
    v = {"windows": False, "hibernado": False, "usado": None}
    with tempfile.TemporaryDirectory() as pasta:
        # "ntfs" é o do kernel 7 em diante; "ntfs3", o de antes.
        if all(rodar("mount", "-t", t, "-o", "ro,noexec,nosuid,nodev", dev, pasta).returncode for t in ("ntfs", "ntfs3")):
            # Só leitura também falha quando o Windows deixou o disco em uso.
            return v | {"windows": True, "hibernado": True}
        try:
            v["windows"] = any(Path(pasta, n, "System32").is_dir() for n in ("Windows", "windows", "WINDOWS"))
            try:
                with open(Path(pasta, "hiberfil.sys"), "rb") as f:
                    v["hibernado"] = f.read(4).lower() in (b"hibr", b"wake", b"rstr")
            except OSError:
                pass
        finally:
            rodar("umount", pasta)
    # Quanto dá para diminuir quem sabe é o ntfsresize, que também recusa um disco com defeito ou em uso.
    r = rodar("ntfsresize", "--info", "--no-progress-bar", dev, limite=600)
    m = re.search(r"You might resize at (\d+) bytes", r.stdout)
    if m:
        v["usado"] = int(m[1])
    elif "volume is full" not in r.stdout + r.stderr:
        v["hibernado"] = v["hibernado"] or r.returncode != 0
    return v


def ao_lado(d, t, partes):
    """Como pôr o Wind OS sem apagar nada: em um espaço vazio, ou diminuindo a maior partição do Windows."""
    if not t or not t["partes"]:
        return {"pode": False, "motivo": ""}
    if any(p.get("bitlocker") for p in partes):
        return {"pode": False, "motivo": "bitlocker"}
    if not uefi() and t["tipo"] == "gpt":
        return {"pode": False, "motivo": "modo"}
    if not uefi() or t["tipo"] != "gpt" or not any(p["tipo"] == ESP for p in t["partes"]):
        return {"pode": False, "motivo": "antigo"}
    if any(p.get("hibernado") for p in partes):
        return {"pode": False, "motivo": "hibernado"}
    inicio, tamanho = max(t["vazios"], key=lambda v: v[1], default=(0, 0))
    if tamanho >= MINIMO:
        return {"pode": True, "vazio": True, "inicio": inicio, "espaco": tamanho}
    ntfs = [p for p in partes if p["fs"] == "ntfs" and p.get("usado")]
    if ntfs:
        p = max(ntfs, key=lambda p: p["tamanho"] - p["usado"])
        menor = -(-max(int(p["usado"] * 1.05), p["usado"] + FOLGA) // MIB) * MIB
        maior = (p["tamanho"] - MINIMO) // MIB * MIB
        if maior >= menor:
            return {"pode": True, "vazio": False, "particao": p["dev"], "espaco": p["tamanho"], "menor": menor, "maior": maior}
    return {"pode": False, "motivo": "cheio" if any(p["fs"] == "ntfs" for p in partes) else "outro"}


def olhar():
    linhas = json.loads(rodar("lsblk", "--json", "--bytes", "--paths", "--output", "NAME,TYPE,SIZE,MODEL,RO,RM,TRAN,FSTYPE,LABEL,MOUNTPOINTS").stdout or '{"blockdevices": []}')
    discos = []
    for b in linhas["blockdevices"]:
        filhos = b.get("children", [])
        montados = [m for x in [b, *filhos] for m in x.get("mountpoints") or [] if m]
        # Fora o pendrive de onde o sistema está rodando, os discos da memória e o que não dá para gravar.
        if b["type"] != "disk" or b["ro"] or re.match(r"/dev/(zram|loop|ram|fd|sr)", b["name"]) or any(m.startswith("/run/live") or m == "/" for m in montados):
            continue
        t = tabela(b["name"])
        fs = {x["name"]: x for x in filhos}
        partes = []
        for p in (t or {"partes": []})["partes"]:
            x = fs.get(p["dev"], {})
            q = {"dev": p["dev"], "tamanho": p["tamanho"], "fs": (x.get("fstype") or "").lower(), "nome": x.get("label") or ""}
            q["bitlocker"] = q["fs"] == "bitlocker"
            if q["fs"] == "ntfs" and p["tamanho"] > 5 * GB:
                q |= ver_ntfs(p["dev"])
            partes.append(q)
        discos.append({
            "dev": b["name"], "modelo": (b.get("model") or "").strip(), "tamanho": b["size"], "removivel": bool(b["rm"]) or b.get("tran") == "usb",
            "windows": any(p.get("windows") or p["bitlocker"] for p in partes),
            "linux": any(p["fs"] in ("ext4", "btrfs", "xfs", "crypto_luks") for p in partes),
            "vazio": not partes and not b.get("fstype"), "cabe": b["size"] >= MINIMO,
            "lado": ao_lado(b, t, partes), "marca": marca(b["name"], b["size"], t),
        })
    # Primeiro os de dentro do computador, do maior para o menor.
    return sorted(discos, key=lambda d: (d["removivel"], not d["cabe"], -d["tamanho"]))


def marca(dev, tamanho, t):
    """Um resumo do disco: se ele mudar entre a escolha e a instalação, nada é feito."""
    return json.dumps([dev, tamanho, t and [t["tipo"], t["id"], [[p["inicio"], p["tamanho"], p["uuid"]] for p in t["partes"]]]])


def conferir(disco, marca_vista):
    tamanho = int(rodar("blockdev", "--getsize64", disco).stdout or 0)
    if marca(disco, tamanho, tabela(disco)) != marca_vista:
        raise Erro("O disco mudou depois que você escolheu. Nada foi apagado: abra o instalador de novo.",
                   "The disk changed after you chose it. Nothing was erased: open the installer again.", disco)


def exigir(pt, en, *comando, entrada=None, limite=600):
    r = rodar(*comando, entrada=entrada, limite=limite)
    if r.returncode:
        raise Erro(pt, en, f"{' '.join(comando)}\n{(r.stdout + r.stderr).strip()[-1200:]}")
    return r.stdout


def soltar(disco):
    linhas = json.loads(rodar("lsblk", "--json", "--paths", "--output", "NAME,MOUNTPOINTS", disco).stdout or '{"blockdevices": []}')
    for b in linhas["blockdevices"]:
        for x in [b, *b.get("children", [])]:
            for m in x.get("mountpoints") or []:
                if m == "[SWAP]":
                    rodar("swapoff", x["name"])
                elif m:
                    exigir("Um programa ainda usa este disco. Feche tudo e tente de novo.", "A program is still using this disk. Close everything and try again.", "umount", m)


def parte_em(disco, inicio):
    rodar("udevadm", "settle", "--timeout=30")
    for p in tabela(disco)["partes"]:
        if p["inicio"] == inicio and Path(p["dev"]).exists():
            return p
    raise Erro("A partição nova não apareceu no disco.", "The new partition did not show up on the disk.", disco)


def diminuir(disco, particao, novo, avisar):
    """Primeiro os arquivos do Windows vão para dentro do tamanho novo; só depois a partição encolhe."""
    antes = tabela(disco)
    p = next(x for x in antes["partes"] if x["dev"] == particao)
    v = ver_ntfs(particao)
    if v["hibernado"] or not v["usado"] or novo % MIB or not v["usado"] < novo < p["tamanho"]:
        raise Erro("O Windows não pode ser diminuído agora. Entre nele, desligue por completo e tente de novo.",
                   "Windows cannot be made smaller right now. Start it, shut it down completely and try again.", f"{particao}: {v}")
    avisar("ensaio")
    pt, en = "Não consegui diminuir o Windows. Os arquivos dele continuam no lugar.", "Could not make Windows smaller. Its files are still in place."
    # Sem --force de propósito: com ele, um disco com defeito passaria.
    exigir(pt, en, "ntfsresize", "--no-action", "--no-progress-bar", "--size", str(novo), particao, limite=3600)
    avisar("diminuir")
    exigir(pt, en, "ntfsresize", "--no-progress-bar", "--size", str(novo), particao, entrada="y\n", limite=6 * 3600)
    numero = re.search(r"\d+$", particao)[0]
    setor = int(rodar("blockdev", "--getss", disco).stdout)
    exigir("Os arquivos do Windows estão inteiros, mas não consegui mudar o tamanho da partição dele.", "The Windows files are intact, but its partition could not be resized.",
           "sfdisk", "--no-reread", "--wipe", "never", "--partno", numero, disco, entrada=f",{novo // setor}\n")
    depois = tabela(disco)
    igual = [(x["inicio"], x["tamanho"] if x["dev"] != particao else novo, x["tipo"], x["uuid"]) for x in antes["partes"]]
    if igual != [(x["inicio"], x["tamanho"], x["tipo"], x["uuid"]) for x in depois["partes"]]:
        raise Erro("A tabela do disco não ficou como devia.", "The partition table did not come out as expected.", f"{antes}\n{depois}")
    rodar("partprobe", disco)
    return p["inicio"] + novo


def nova(disco, inicio, tamanho):
    setor = int(rodar("blockdev", "--getss", disco).stdout)
    exigir("Não consegui criar o espaço do Wind OS.", "Could not create the space for Wind OS.", "sfdisk", "--append", "--no-reread", "--wipe", "never", "--wipe-partitions", "always", disco,
           entrada=f'start={inicio // setor}, size={tamanho // setor}, type={RAIZ.upper()}, name="Wind OS"\n')
    rodar("partprobe", disco)
    return parte_em(disco, inicio)


def preparar(escolha, avisar=lambda passo: None):
    """Faz o que a pessoa escolheu e devolve as partições no formato que os próximos passos do Calamares leem."""
    disco = escolha["disco"]
    avisar("conferir")
    conferir(disco, escolha["marca"])
    soltar(disco)
    # Guarda como o disco era, para quem precisar desfazer à mão.
    copia = rodar("sfdisk", "--dump", disco).stdout
    if copia:
        Path("/run/windos-instalador").mkdir(exist_ok=True)
        Path("/run/windos-instalador/disco-antes.txt").write_text(copia)
    esp = None
    if escolha["modo"] == "apagar":
        avisar("apagar")
        for x in reversed((tabela(disco) or {"partes": []})["partes"]):
            rodar("wipefs", "--all", "--quiet", x["dev"])
        rodar("wipefs", "--all", "--quiet", disco)
        receita = ("label: gpt\n" f'size=512MiB, type={ESP.upper()}, name="EFI"\n' f'type={RAIZ.upper()}, name="Wind OS"\n') if uefi() else "label: dos\ntype=83, bootable\n"
        exigir("Não consegui criar a tabela do disco.", "Could not create the partition table.", "sfdisk", "--wipe", "always", "--wipe-partitions", "always", disco, entrada=receita)
        rodar("partprobe", disco)
        partes = tabela(disco)["partes"]
        if uefi():
            esp = parte_em(disco, partes[0]["inicio"])
            exigir("Não consegui preparar a partida.", "Could not prepare the boot partition.", "mkfs.vfat", "-F", "32", "-n", "EFI", esp["dev"])
        raiz = parte_em(disco, partes[-1]["inicio"])
    else:
        t = tabela(disco)
        esp = next(p for p in t["partes"] if p["tipo"] == ESP)
        if escolha.get("particao"):
            inicio = diminuir(disco, escolha["particao"], int(escolha["novo"]), avisar)
            tamanho = next(n for a, n in tabela(disco)["vazios"] if a == inicio)
        else:
            inicio = int(escolha["inicio"])
            tamanho = next(n for a, n in t["vazios"] if a == inicio)
        avisar("criar")
        raiz = nova(disco, inicio, tamanho)
    exigir("Não consegui formatar o espaço do Wind OS.", "Could not format the space for Wind OS.", "mkfs.btrfs", "--force", "--quiet", "--label", "Wind OS", raiz["dev"])
    rodar("udevadm", "settle", "--timeout=30")

    def descrever(p, onde, fs, nossa):
        uuid = rodar("blkid", "--probe", "--match-tag", "UUID", "--output", "value", p["dev"]).stdout.strip()
        return {"device": p["dev"], "partlabel": "", "partuuid": p["uuid"], "mountPoint": onde, "fsName": fs, "fs": fs, "parttype": p["tipo"], "partattrs": 0, "features": {}, "uuid": uuid, "claimed": nossa}

    return [descrever(raiz, "/", "btrfs", True), *([descrever(esp, "/boot/efi", "fat32", escolha["modo"] == "apagar")] if esp else [])]
