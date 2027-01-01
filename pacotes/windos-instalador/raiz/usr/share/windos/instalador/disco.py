"""Os discos do computador: o que tem em cada um, onde o Wind OS cabe, e como abrir espaço para ele.

"olhar" não muda nada e é o que a tela do disco mostra. "preparar" faz o que a pessoa confirmou no resumo, e antes confere
que o disco continua igual ao que ela viu.
"""
import json
import os
import re
import stat
import subprocess
import tempfile
from pathlib import Path

import registro

MIB = 1 << 20
GB = 10**9
MINIMO = 25 * GB  # para o Wind OS
FOLGA = 15 * GB  # o que sobra livre em quem é diminuído, no mínimo
EFI = 512 * MIB  # a partição de partida, quando é preciso uma só do Wind OS
ESP = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
CASA = "933ac7e1-2eb4-4f13-b844-0e14e2aef915"  # "Linux home"
TROCA = "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f"  # "Linux swap"
RAIZ = "4f68bce3-e8cd-4db1-96e7-fbcaf984b709"  # "Linux root (x86-64)"
RESERVADA = "e3c9e316-0b5c-4db8-817d-f92df00215ae"  # a do Windows, sem arquivos
CONSERTO = "de94bba4-06d1-4d40-a16a-bfd50179d6ac"  # a recuperação do Windows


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


def ler_sondagem(raiz, caminho, limite=65536, prefixo=False):
    """Leia só arquivos regulares do disco sondado, nunca atalhos ou FIFOs."""
    partes = Path(caminho).parts
    if not partes or any(p in ("/", "..", ".") for p in partes):
        raise ValueError("caminho inválido")
    diretorio = os.open(raiz, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        for nome in partes[:-1]:
            proximo = os.open(nome, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=diretorio)
            os.close(diretorio)
            diretorio = proximo
        arquivo = os.open(partes[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=diretorio)
        with os.fdopen(arquivo, "rb") as f:
            info = os.fstat(f.fileno())
            if not stat.S_ISREG(info.st_mode) or not prefixo and info.st_size > limite:
                raise ValueError("arquivo inválido")
            dados = f.read(limite if prefixo else limite + 1)
            if len(dados) > limite:
                raise ValueError("arquivo muito grande")
            return dados
    finally:
        os.close(diretorio)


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
                v["hibernado"] = ler_sondagem(pasta, "hiberfil.sys", 4, prefixo=True).lower() in (b"hibr", b"wake", b"rstr")
            except FileNotFoundError:
                pass
            except (OSError, ValueError):
                # Se o arquivo existe, mas não pôde ser examinado, não arrisque diminuir o NTFS.
                v["hibernado"] = True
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


def ver_linux(dev, fs):
    """O nome do sistema que está em uma partição do Linux e quanto ela ocupa, sem escrever nada nela."""
    v = {"sistema": "", "ocupado": None, "sujo": False}
    if fs == "ext4":
        r = rodar("dumpe2fs", "-h", dev)
        n = dict(re.findall(r"^(Block count|Free blocks|Block size|Filesystem state|Filesystem features): +(.*)$", r.stdout, re.M))
        try:
            v["usado"] = (int(n["Block count"]) - int(n["Free blocks"])) * int(n["Block size"])
            # Um sistema suspenso no disco, ou que apagou no meio, ainda tem o que gravar aqui.
            v["sujo"] = n["Filesystem state"] != "clean" or "needs_recovery" in n["Filesystem features"]
        except (KeyError, ValueError):
            v["sujo"] = True
    somente = {"ext4": "ro,noload", "ext3": "ro,noload", "xfs": "ro,norecovery", "btrfs": "ro,rescue=nologreplay,subvolid=5"}.get(fs, "ro")
    with tempfile.TemporaryDirectory() as pasta:
        if rodar("mount", "-t", fs, "-o", somente + ",noexec,nosuid,nodev", dev, pasta).returncode:
            return v
        try:
            uso = os.statvfs(pasta)
            v["ocupado"] = (uso.f_blocks - uso.f_bfree) * uso.f_frsize
            for sub in (".", "@", "root", "@rootfs"):
                for f in ("usr/lib/os-release", "etc/os-release"):
                    try:
                        m = re.search(r'^PRETTY_NAME="?([^"\n]{1,60})', ler_sondagem(pasta, Path(sub, f)).decode(errors="replace"), re.M)
                    except (OSError, ValueError):
                        continue
                    if m:
                        return v | {"sistema": m[1]}
        finally:
            rodar("umount", pasta)
    return v


def tipo_de(p, x):
    """O que uma partição é, para a tela dizer com um nome comum."""
    if p["tipo"] == ESP:
        return "efi"
    if p["tipo"] in (RESERVADA, CONSERTO):
        return "recuperacao" if p["tipo"] == CONSERTO else "reservada"
    fs = x["fs"]
    if fs in ("bitlocker", "crypto_luks"):
        return "trancada"
    if fs.endswith("_member"):
        return "conjunto"
    if x.get("windows"):
        return "windows"
    if x.get("sistema"):
        return "linux"
    return "swap" if fs in ("swap", "swsuspend") else "arquivos" if fs else "outra"


def encolher(p, x):
    """Até onde dá para diminuir uma partição, com folga para o sistema dela continuar vivendo."""
    if x["fs"] not in ("ntfs", "ext4") or not x.get("usado") or x.get("hibernado") or x.get("sujo"):
        return None
    menor = -(-max(int(x["usado"] * 1.05), x["usado"] + FOLGA) // MIB) * MIB
    maior = (p["tamanho"] - MINIMO) // MIB * MIB
    return {"menor": menor, "maior": maior} if maior >= menor else None


def partidas(t):
    """As partições EFI do disco com espaço, e de qual partição é o Debian que liga por ali ("" quando não há um)."""
    achadas = []
    for p in (t or {"partes": []})["partes"]:
        if p["tipo"] != ESP:
            continue
        with tempfile.TemporaryDirectory() as pasta:
            if rodar("mount", "-t", "vfat", "-o", "ro,noexec,nosuid,nodev", p["dev"], pasta).returncode:
                continue
            try:
                uso = os.statvfs(pasta)
                debian = next((d for e in Path(pasta).iterdir() if e.name.lower() == "efi" for d in e.iterdir() if d.name.lower() == "debian"), None)
                dono = ""
                if debian:
                    try:
                        m = re.search(r"search\.fs_uuid ([0-9A-Fa-f-]+)", ler_sondagem(pasta, (debian / "grub.cfg").relative_to(pasta)).decode(errors="replace"))
                    except (OSError, ValueError):
                        m = None
                    dono = m[1] if m else "?"
                if uso.f_bavail * uso.f_frsize >= 40 * MIB:
                    achadas.append((p["dev"], dono))
            finally:
                rodar("umount", pasta)
    return achadas


def partida(efis, sai=""):
    """Em qual partição EFI o Wind OS liga: a que já existe no disco. "" pede uma própria.

    Dois Debian usariam a mesma pasta, e o outro deixaria de ligar sozinho: só vale se ele é o que sai do disco."""
    return next((dev for dev, dono in efis if not dono or sai and dono == sai), "")


def lugares(t, partes, efis):
    """Tudo o que há no disco, na ordem, com os espaços livres, e em quais dá para instalar."""
    lista = []
    dormindo = any(x.get("hibernado") or x["fs"] == "swsuspend" for x in partes)
    for p, x in zip(t["partes"], partes):
        tipo = tipo_de(p, x)
        pequena, preso = p["tamanho"] < MINIMO, tipo in ("efi", "reservada", "recuperacao", "conjunto")
        # Com um sistema suspenso no disco, só dá para usar o lugar dele mesmo.
        dorme = dormindo and not x.get("hibernado")
        lista.append({"dev": p["dev"], "inicio": p["inicio"], "tamanho": p["tamanho"], "tipo": tipo, "fs": x["fs"], "nome": x["nome"], "sistema": x.get("sistema", ""),
                      "ocupado": x.get("ocupado") or x.get("usado"), "pode": not (pequena or preso or dorme),
                      "motivo": "pequena" if pequena else "presa" if preso else "hibernado" if dorme else "",
                      "encolhe": None if dormindo else encolher(p, x), "efi": partida(efis), "efi_sai": partida(efis, x.get("uuid", ""))})
    for inicio, tamanho in t["vazios"]:
        # Restos de poucos megabytes entre as partições só atrapalhariam a leitura.
        if tamanho >= 100 * MIB:
            cabe = tamanho >= MINIMO
            lista.append({"dev": "", "inicio": inicio, "tamanho": tamanho, "tipo": "vazio", "fs": "", "nome": "", "sistema": "", "ocupado": None, "pode": cabe and not dormindo,
                          "motivo": "" if cabe and not dormindo else "hibernado" if cabe else "pequena", "encolhe": None, "efi": partida(efis), "efi_sai": partida(efis)})
    return sorted(lista, key=lambda x: x["inicio"])


def impede(t):
    """Por que não dá para dividir este disco com outro sistema, se for o caso."""
    if not t or not t["partes"]:
        return "vazio"
    if not uefi() and t["tipo"] == "gpt":
        return "modo"
    return "" if uefi() and t["tipo"] == "gpt" else "antigo"


def ao_lado(t, partes, onde):
    """O caminho de um clique: o maior espaço vazio, ou diminuir quem tem mais espaço sobrando."""
    if not t or not t["partes"]:
        return {"pode": False, "motivo": ""}
    if any(p["bitlocker"] for p in partes):
        return {"pode": False, "motivo": "bitlocker"}
    if impede(t):
        return {"pode": False, "motivo": impede(t)}
    if any(p.get("hibernado") or p["fs"] == "swsuspend" for p in partes):
        return {"pode": False, "motivo": "hibernado"}
    vazio = max((x for x in onde if x["tipo"] == "vazio" and x["pode"]), key=lambda x: x["tamanho"], default=None)
    if vazio:
        return {"pode": True, "vazio": True, "inicio": vazio["inicio"], "espaco": vazio["tamanho"]}
    x = max((x for x in onde if x["encolhe"]), key=lambda x: x["encolhe"]["maior"] - x["encolhe"]["menor"], default=None)
    if x:
        return {"pode": True, "vazio": False, "particao": x["dev"], "inicio": x["inicio"], "espaco": x["tamanho"], "dono": "Windows" if x["tipo"] == "windows" else x["sistema"]} | x["encolhe"]
    return {"pode": False, "motivo": "cheio" if any(p["fs"] in ("ntfs", "ext4") for p in partes) else "outro"}


def arvore(dispositivo):
    """Inclui mapeadores/partições aninhadas; o pendrive pode estar por trás do Ventoy."""
    yield dispositivo
    for filho in dispositivo.get("children", []):
        yield from arvore(filho)


def monta_sistema(dispositivo):
    return any(m == "/" or m == "/run/live" or m.startswith("/run/live/") or m == "/run/initramfs" or m.startswith("/run/initramfs/")
               for x in arvore(dispositivo) for m in x.get("mountpoints") or [] if m)


def olhar():
    linhas = json.loads(rodar("lsblk", "--json", "--bytes", "--paths", "--output", "NAME,TYPE,SIZE,MODEL,RO,RM,TRAN,FSTYPE,LABEL,UUID,MOUNTPOINTS").stdout or '{"blockdevices": []}')
    discos = []
    for b in linhas["blockdevices"]:
        filhos = b.get("children", [])
        # Fora o pendrive de onde o sistema está rodando, os discos da memória e o que não dá para gravar.
        if b["type"] != "disk" or b["ro"] or re.match(r"/dev/(zram|loop|ram|fd|sr)", b["name"]) or monta_sistema(b):
            continue
        t = tabela(b["name"])
        fs = {x["name"]: x for x in filhos}
        partes = []
        for p in (t or {"partes": []})["partes"]:
            x = fs.get(p["dev"], {})
            q = {"dev": p["dev"], "tamanho": p["tamanho"], "fs": (x.get("fstype") or "").lower(), "nome": x.get("label") or "", "uuid": x.get("uuid") or ""}
            q["bitlocker"] = q["fs"] == "bitlocker"
            if q["fs"] == "ntfs" and p["tamanho"] > 5 * GB and p["tipo"] != CONSERTO:
                q |= ver_ntfs(p["dev"])
            elif q["fs"] in ("ext4", "ext3", "btrfs", "xfs", "f2fs") and p["tamanho"] > 5 * GB:
                q |= ver_linux(p["dev"], q["fs"])
            partes.append(q)
        onde = lugares(t, partes, partidas(t)) if t and not impede(t) else []
        discos.append({
            "dev": b["name"], "modelo": (b.get("model") or "").strip(), "tamanho": b["size"], "removivel": bool(b["rm"]) or b.get("tran") == "usb",
            "windows": any(p.get("windows") or p["bitlocker"] for p in partes),
            "linux": any(p["fs"] in ("ext4", "btrfs", "xfs", "crypto_luks") for p in partes),
            "vazio": not partes and not filhos and not b.get("fstype"), "cabe": b["size"] >= MINIMO,
            "lado": ao_lado(t, partes, onde), "lugares": onde, "impede": impede(t), "uefi": uefi(), "dormindo": any(x.get("hibernado") or x["fs"] == "swsuspend" for x in partes), "efi": onde[0]["efi"] if onde else "",
            "bitlocker": any(p["bitlocker"] for p in partes), "marca": marca(b["name"], b["size"], t),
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
    registro.comando(*comando)
    r = rodar(*comando, entrada=entrada, limite=limite)
    if r.returncode:
        raise Erro(pt, en, f"{' '.join(comando)}\n{(r.stdout + r.stderr).strip()[-1200:]}")
    return r.stdout


def validar_alvo(disco):
    """Não confiar apenas no disco desenhado na tela: verificar o destino atual antes de escrever."""
    if not isinstance(disco, str) or not disco.startswith("/dev/") or ".." in Path(disco).parts:
        raise Erro("Este não é um disco válido.", "This is not a valid disk.")
    r = rodar("lsblk", "--json", "--paths", "--output", "NAME,TYPE,RO,MOUNTPOINTS", "--", disco)
    try:
        b, = json.loads(r.stdout)["blockdevices"]
    except (ValueError, KeyError, TypeError):
        raise Erro("Não encontrei o disco escolhido.", "Could not find the selected disk.", disco)
    if r.returncode or b["name"] != disco or b["type"] != "disk" or b["ro"] or monta_sistema(b):
        raise Erro("O disco escolhido está protegido ou em uso pelo sistema.", "The selected disk is protected or in use by the system.", disco)
    # Mapeadores ativos não podem ser simplesmente apagados durante o uso.
    if any(x["type"] != "part" for x in list(arvore(b))[1:]):
        raise Erro("Há um volume aberto neste disco. Feche-o antes de instalar.", "There is an open volume on this disk. Close it before installing.", disco)


def soltar(disco):
    r = rodar("lsblk", "--json", "--paths", "--output", "NAME,MOUNTPOINTS", disco)
    try:
        linhas = json.loads(r.stdout)
        b, = linhas["blockdevices"]
        if r.returncode or b["name"] != disco:
            raise ValueError(disco)
    except (ValueError, KeyError, TypeError):
        raise Erro("Não consegui conferir se o disco está em uso.", "Could not check whether the disk is in use.", disco)
    for b in linhas["blockdevices"]:
        for x in reversed(list(arvore(b))):
            for m in x.get("mountpoints") or []:
                if m == "[SWAP]":
                    exigir("A memória de troca ainda está em uso. Feche os programas e tente de novo.", "Swap is still in use. Close programs and try again.", "swapoff", x["name"])
                elif m:
                    exigir("Um programa ainda usa este disco. Feche tudo e tente de novo.", "A program is still using this disk. Close everything and try again.", "umount", m)


def geometria(p):
    # sysfs sempre expressa os setores em 512 bytes, mesmo em discos 4Kn.
    sys = Path("/sys/class/block") / Path(p["dev"]).name
    try:
        return (int((sys / "start").read_text()) * 512, int((sys / "size").read_text()) * 512)
    except (OSError, ValueError):
        return None


def parte_em(disco, inicio):
    rodar("udevadm", "settle", "--timeout=30")
    for p in (tabela(disco) or {"partes": []})["partes"]:
        if p["inicio"] == inicio and Path(p["dev"]).exists() and geometria(p) == (p["inicio"], p["tamanho"]):
            return p
    raise Erro("A partição nova não apareceu no disco.", "The new partition did not show up on the disk.", disco)


def conferir_tabela(disco, antes, sem="", tamanhos=None):
    """Depois de cada mudança na tabela: todas as outras partições têm de estar exatamente como antes."""
    def ficha(t, tamanhos):
        return [(p["dev"], p["inicio"], tamanhos.get(p["dev"], p["tamanho"]), p["tipo"], p["uuid"]) for p in t["partes"]]
    devia = [x for x in ficha(antes, tamanhos or {}) if x[0] != sem]
    # As criadas agora ficam de fora da comparação: só entra o que já existia.
    ficou = [x for x in ficha(tabela(disco), {}) if x[1] in {d[1] for d in devia}]
    if devia != ficou:
        raise Erro("A tabela do disco não ficou como devia.", "The partition table did not come out as expected.", f"{devia}\n{ficou}")


def numero(dev):
    return re.search(r"\d+$", dev)[0]


def diminuir(disco, particao, novo, avisar):
    """Primeiro os arquivos vão para dentro do tamanho novo; só depois a partição encolhe."""
    antes = tabela(disco)
    p = next(x for x in antes["partes"] if x["dev"] == particao)
    fs = rodar("blkid", "--probe", "--match-tag", "TYPE", "--output", "value", particao).stdout.strip()
    v = ver_ntfs(particao) if fs == "ntfs" else ver_linux(particao, fs) if fs == "ext4" else {}
    if not v.get("usado") or v.get("hibernado") or v.get("sujo") or novo % MIB or not v["usado"] < novo < p["tamanho"]:
        raise Erro("O sistema que já está aí não pode ser diminuído agora. Entre nele, desligue por completo e tente de novo.",
                   "The system already there cannot be made smaller right now. Start it, shut it down completely and try again.", f"{particao}: {fs} {v}")
    avisar("ensaio")
    pt, en = "Não consegui diminuir a partição. Os arquivos dela continuam no lugar.", "Could not make the partition smaller. Its files are still in place."
    # Sem forçar, de propósito: assim um disco com defeito não passa.
    if fs == "ntfs":
        exigir(pt, en, "ntfsresize", "--no-action", "--no-progress-bar", "--size", str(novo), particao, limite=3600)
        avisar("diminuir")
        exigir(pt, en, "ntfsresize", "--no-progress-bar", "--size", str(novo), particao, entrada="y\n", limite=6 * 3600)
    else:
        # O resize2fs só aceita depois desta conferência, que com "-n" não escreve nada.
        exigir(pt, en, "e2fsck", "-f", "-n", particao, limite=3600)
        r = rodar("e2fsck", "-f", "-p", particao, limite=3600)
        if r.returncode > 1:
            raise Erro(pt, en, (r.stdout + r.stderr).strip()[-1200:])
        avisar("diminuir")
        exigir(pt, en, "resize2fs", particao, f"{novo // 1024}K", limite=6 * 3600)
        exigir(pt, en, "e2fsck", "-f", "-n", particao, limite=3600)
    setor = int(rodar("blockdev", "--getss", disco).stdout)
    exigir("Os arquivos estão inteiros, mas não consegui mudar o tamanho da partição.", "The files are intact, but the partition could not be resized.",
           "sfdisk", "--no-reread", "--wipe", "never", "--partno", numero(particao), disco, entrada=f",{novo // setor}\n")
    conferir_tabela(disco, antes, tamanhos={particao: novo})
    rodar("partprobe", disco)
    parte_em(disco, p["inicio"])
    return p["inicio"] + novo


def nova(disco, inicio, tamanho, tipo=RAIZ, nome="Wind OS"):
    antes = tabela(disco)
    setor = int(rodar("blockdev", "--getss", disco).stdout)
    exigir("Não consegui criar o espaço do Wind OS.", "Could not create the space for Wind OS.", "sfdisk", "--append", "--no-reread", "--wipe", "never", "--wipe-partitions", "always", disco,
           entrada=f'start={inicio // setor}, size={tamanho // setor}, type={tipo.upper()}, name="{nome}"\n')
    conferir_tabela(disco, antes)
    rodar("partprobe", disco)
    return parte_em(disco, inicio)


def tamanho_livre(t, escolha):
    """Confere o tamanho confirmado antes de qualquer escrita, sem arredondar para fora do espaço."""
    try:
        inicio = escolha["inicio"]
        total = next(n for a, n in t["vazios"] if a == inicio)
        tamanho = escolha.get("livre", total)
        if type(inicio) is not int or type(tamanho) is not int or tamanho % MIB or not MINIMO <= tamanho <= total:
            raise ValueError(tamanho)
    except (KeyError, TypeError, ValueError, StopIteration) as e:
        raise Erro("O espaço livre escolhido não está mais disponível.", "The chosen free space is no longer available.", str(e)) from e
    return inicio, tamanho


def abrir_lugar(disco, escolha, avisar):
    """Deixa livre o pedaço escolhido, e só ele. Devolve onde começa e o tamanho."""
    t = tabela(disco)
    if escolha.get("novo"):
        # Só o pedaço que sai dela, mesmo que ao lado haja espaço livre: é o que o resumo prometeu.
        p = next(x for x in t["partes"] if x["dev"] == escolha["particao"])
        return diminuir(disco, p["dev"], int(escolha["novo"]), avisar), (p["tamanho"] - int(escolha["novo"])) // MIB * MIB
    if escolha.get("particao"):
        p = next(x for x in t["partes"] if x["dev"] == escolha["particao"])
        if p["tipo"] in (ESP, RESERVADA, CONSERTO) or p["tamanho"] < MINIMO:
            raise Erro("Esta partição não pode ser usada.", "This partition cannot be used.", p["dev"])
        avisar("apagar")
        apagar_particao(disco, p["dev"])
        return p["inicio"], p["tamanho"] // MIB * MIB
    return tamanho_livre(t, escolha)


# O que "Montar as partições" sabe criar: tipo na tabela, nome, menor e maior tamanho, e os formatos.
USOS = {"/": (RAIZ, "Wind OS", MINIMO, None, ("btrfs", "ext4")), "/home": (CASA, "Home", GB, None, ("btrfs", "ext4")), "swap": (TROCA, "Swap", GB, 128 * GB, ("swap",))}
GUARDA = ("ext4", "ext3", "btrfs", "xfs", "f2fs")  # os formatos de uma pasta pessoal que já existe


def planejar(t, escolha):
    """Confere o plano inteiro antes de tocar no disco e devolve o que fazer, na ordem. Não lê nem escreve nada.

    O plano: {"zerar", "diminuir": [{"dev", "novo"}], "apagar": [dev], "usar": [{"dev", "uso"}], "criar": [{"inicio", "tamanho", "uso", "fs"}]}."""
    def nao(detalhe):
        raise Erro("O plano das partições não fecha. Nada foi mudado: refaça na tela do disco.",
                   "The partition plan does not add up. Nothing was changed: redo it on the disk screen.", detalhe)

    def inteiro(n):
        if type(n) is not int or n <= 0 or n % MIB:
            nao(f"tamanho {n!r}")
        return n

    zerar = escolha.get("zerar") is True
    listas = {k: escolha.get(k) or [] for k in ("diminuir", "apagar", "usar", "criar")}
    partes = {} if zerar else {p["dev"]: p for p in t["partes"]}
    if zerar and (listas["diminuir"] or listas["apagar"] or listas["usar"]):
        nao("zerar com partições escolhidas")
    mexidas = [x["dev"] for x in listas["diminuir"] + listas["usar"]] + listas["apagar"]
    if len(mexidas) != len(set(mexidas)) or any(d not in partes for d in mexidas):
        nao(f"partições {mexidas}")
    if any(partes[d]["tipo"] in (ESP, RESERVADA, CONSERTO) for d in mexidas):
        nao("partição de partida ou de recuperação")
    for x in listas["diminuir"]:
        if inteiro(x["novo"]) >= partes[x["dev"]]["tamanho"]:
            nao(f"diminuir {x}")
    for x in listas["usar"]:
        if x["uso"] not in ("/home", "swap"):
            nao(f"usar {x}")
    # Os espaços livres depois de diminuir e apagar, juntando os que se encostam.
    livres = [(a, a + n) for a, n in t["vazios"]]
    livres += [(p["inicio"], p["inicio"] + p["tamanho"]) for d, p in partes.items() if d in listas["apagar"]]
    livres += [(partes[x["dev"]]["inicio"] + x["novo"], partes[x["dev"]]["inicio"] + partes[x["dev"]]["tamanho"]) for x in listas["diminuir"]]
    juntos = []
    for a, b in sorted(livres):
        # Entre duas partições pode haver restos de menos de 1 MiB.
        if juntos and a - juntos[-1][1] < MIB:
            juntos[-1][1] = max(b, juntos[-1][1])
        else:
            juntos.append([a, b])
    criar, fim = sorted(listas["criar"], key=lambda x: inteiro(x["inicio"])), 0
    for x in criar:
        a, b = x["inicio"], x["inicio"] + inteiro(x["tamanho"])
        if x["uso"] not in USOS:
            nao(f"uso {x['uso']!r}")
        _, _, menor, maior, formatos = USOS[x["uso"]]
        if x["tamanho"] < menor or maior and x["tamanho"] > maior or x.get("fs", formatos[0]) not in formatos:
            nao(f"criar {x}")
        if a < fim or not any(i <= a and b <= f for i, f in juntos):
            nao(f"{x} não cabe em {juntos}")
        fim = b
    usos = [x["uso"] for x in criar + listas["usar"]]
    if [x["uso"] for x in criar].count("/") != 1 or len(usos) != len(set(usos)):
        nao(f"usos {usos}")
    return {"zerar": zerar, "criar": criar} | {k: listas[k] for k in ("diminuir", "apagar", "usar")}


def espaco_zerado(disco):
    """O disco como fica com uma tabela nova, antes de ela existir: o começo e o fim são os que o sfdisk deixa."""
    total = int(rodar("blockdev", "--getsize64", disco).stdout or 0)
    return {"tipo": "gpt", "id": "", "partes": [], "vazios": [(MIB, max(0, total // MIB - 2) * MIB)]}


def formatar(dev, fs, nome):
    comando = {"btrfs": ("mkfs.btrfs", "--force", "--quiet", "--label", nome), "ext4": ("mkfs.ext4", "-F", "-q", "-L", nome), "swap": ("mkswap", "--label", nome)}[fs]
    exigir("Não consegui formatar uma das partições novas.", "Could not format one of the new partitions.", *comando, dev)


def montar(disco, escolha, avisar, vista):
    """As partições do jeito que a pessoa montou. Devolve [(partição, onde, formato, nossa)]."""
    plano = planejar(vista, escolha)
    if not uefi() or vista["tipo"] != "gpt":
        raise Erro("Este disco precisa do particionador completo.", "This disk needs the full partition tool.", vista["tipo"])
    for x in plano["usar"]:
        fs = rodar("blkid", "--probe", "--match-tag", "TYPE", "--output", "value", x["dev"]).stdout.strip()
        if fs not in (GUARDA if x["uso"] == "/home" else ("swap",)):
            raise Erro("Uma das partições escolhidas mudou de formato.", "One of the chosen partitions changed its format.", f"{x}: {fs}")
    donos = {rodar("blkid", "--probe", "--match-tag", "UUID", "--output", "value", d).stdout.strip() for d in plano["apagar"]} - {""}
    efi = "" if plano["zerar"] else next((dev for dev, dono in partidas(vista) if not dono or dono in donos), "")
    if plano["zerar"]:
        avisar("apagar")
        for x in reversed((tabela(disco) or {"partes": []})["partes"]):
            exigir("Não consegui apagar o disco escolhido.", "Could not erase the selected disk.", "wipefs", "--all", "--quiet", x["dev"])
        exigir("Não consegui apagar o disco escolhido.", "Could not erase the selected disk.", "wipefs", "--all", "--quiet", disco)
        exigir("Não consegui criar a tabela do disco.", "Could not create the partition table.", "sfdisk", "--wipe", "always", disco, entrada="label: gpt\n")
        rodar("partprobe", disco)
    for x in plano["diminuir"]:
        diminuir(disco, x["dev"], x["novo"], avisar)
    if plano["apagar"]:
        avisar("apagar")
    for dev in plano["apagar"]:
        apagar_particao(disco, dev)
    avisar("criar")
    esp, feitas = None, []
    for x in plano["criar"]:
        inicio, tamanho, (tipo, nome, _, _, formatos) = x["inicio"], x["tamanho"], USOS[x["uso"]]
        if x["uso"] == "/" and not efi:
            # Nenhuma partição de partida serve: o sistema cede o começo do lugar dele para uma.
            esp = nova(disco, inicio, EFI, ESP, "EFI Wind OS")
            exigir("Não consegui preparar a partida.", "Could not prepare the boot partition.", "mkfs.vfat", "-F", "32", "-n", "EFI", esp["dev"])
            inicio, tamanho = inicio + EFI, tamanho - EFI
        p, fs = nova(disco, inicio, tamanho, tipo, nome), x.get("fs", formatos[0])
        formatar(p["dev"], fs, nome)
        feitas.append((p, x["uso"], fs, True))
    atual = {p["dev"]: p for p in tabela(disco)["partes"]}
    for x in plano["usar"]:
        fs = rodar("blkid", "--probe", "--match-tag", "TYPE", "--output", "value", x["dev"]).stdout.strip()
        feitas.append((atual[x["dev"]], x["uso"], fs, x["uso"] == "swap"))
    feitas.append((esp, "/boot/efi", "fat32", True) if esp else (atual[efi], "/boot/efi", "fat32", False))
    # O sistema é montado antes de tudo o que fica dentro dele.
    return sorted(feitas, key=lambda f: f[1] != "/")


def apagar_particao(disco, dev):
    antes = tabela(disco)
    exigir("Não consegui apagar a partição escolhida.", "Could not erase the partition you chose.", "wipefs", "--all", "--quiet", dev)
    exigir("Não consegui apagar a partição escolhida.", "Could not erase the partition you chose.", "sfdisk", "--no-reread", "--delete", disco, numero(dev))
    conferir_tabela(disco, antes, sem=dev)
    rodar("partprobe", disco)


def preparar(escolha, avisar=lambda passo: None):
    """Faz o que a pessoa escolheu e devolve as partições no formato que os próximos passos do Calamares leem."""
    disco = escolha["disco"]
    if escolha["modo"] not in ("apagar", "lugar", "lado", "montar"):
        raise Erro("Modo de instalação inválido.", "Invalid installation mode.")
    avisar("conferir")
    validar_alvo(disco)
    conferir(disco, escolha["marca"])
    vista = None
    if escolha["modo"] == "montar":
        vista = espaco_zerado(disco) if escolha.get("zerar") is True else tabela(disco)
        planejar(vista or {"partes": [], "vazios": []}, escolha)
    elif escolha["modo"] != "apagar" and not escolha.get("particao"):
        tamanho_livre(tabela(disco), escolha)
    soltar(disco)
    # Guarda como o disco era, para quem precisar desfazer à mão.
    copia = rodar("sfdisk", "--dump", disco).stdout
    if copia:
        Path("/run/windos-instalador").mkdir(exist_ok=True)
        Path("/run/windos-instalador/disco-antes.txt").write_text(copia)

    def descrever(p, onde, fs, nossa):
        uuid = rodar("blkid", "--probe", "--match-tag", "UUID", "--output", "value", p["dev"]).stdout.strip()
        # O nome que o Calamares dá ao swap. Ele não tem lugar na árvore de pastas.
        onde, fs = ("", "linuxswap") if onde == "swap" else (onde, fs)
        return {"device": p["dev"], "partlabel": "", "partuuid": p["uuid"], "mountPoint": onde, "fsName": fs, "fs": fs, "parttype": p["tipo"], "partattrs": 0, "features": {}, "uuid": uuid, "claimed": nossa}

    if vista:
        feitas = montar(disco, escolha, avisar, vista)
        rodar("udevadm", "settle", "--timeout=30")
        return [descrever(*f) for f in feitas]
    esp, ja = None, ""
    if escolha["modo"] == "apagar":
        avisar("apagar")
        for x in reversed((tabela(disco) or {"partes": []})["partes"]):
            exigir("Não consegui apagar o disco escolhido.", "Could not erase the selected disk.", "wipefs", "--all", "--quiet", x["dev"])
        exigir("Não consegui apagar o disco escolhido.", "Could not erase the selected disk.", "wipefs", "--all", "--quiet", disco)
        receita = ("label: gpt\n" f'size=512MiB, type={ESP.upper()}, name="EFI"\n' f'type={RAIZ.upper()}, name="Wind OS"\n') if uefi() else "label: dos\ntype=83, bootable\n"
        exigir("Não consegui criar a tabela do disco.", "Could not create the partition table.", "sfdisk", "--wipe", "always", "--wipe-partitions", "always", disco, entrada=receita)
        rodar("partprobe", disco)
        partes = tabela(disco)["partes"]
        if uefi():
            esp = parte_em(disco, partes[0]["inicio"])
            exigir("Não consegui preparar a partida.", "Could not prepare the boot partition.", "mkfs.vfat", "-F", "32", "-n", "EFI", esp["dev"])
        raiz = parte_em(disco, partes[-1]["inicio"])
    else:
        sai = "" if escolha.get("novo") or not escolha.get("particao") else rodar("blkid", "--probe", "--match-tag", "UUID", "--output", "value", escolha["particao"]).stdout.strip()
        ja = partida(partidas(tabela(disco)), sai)
        inicio, tamanho = abrir_lugar(disco, escolha, avisar)
        avisar("criar")
        if ja:
            esp = next(p for p in tabela(disco)["partes"] if p["dev"] == ja)
        else:
            esp = nova(disco, inicio, EFI, ESP, "EFI Wind OS")
            exigir("Não consegui preparar a partida.", "Could not prepare the boot partition.", "mkfs.vfat", "-F", "32", "-n", "EFI", esp["dev"])
            inicio, tamanho = inicio + EFI, tamanho - EFI
        raiz = nova(disco, inicio, tamanho)
    exigir("Não consegui formatar o espaço do Wind OS.", "Could not format the space for Wind OS.", "mkfs.btrfs", "--force", "--quiet", "--label", "Wind OS", raiz["dev"])
    rodar("udevadm", "settle", "--timeout=30")
    return [descrever(raiz, "/", "btrfs", True), *([descrever(esp, "/boot/efi", "fat32", not ja)] if esp else [])]
