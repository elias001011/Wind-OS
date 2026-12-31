"""A versão nova do próprio instalador, para o pendrive não precisar ser refeito a cada uma.

Vem do repositório do Wind OS e de nenhum outro lugar: o apt só aceita o que a chave dos pacotes assinou, que já está
no pendrive. Acontece na tela da Internet, antes de qualquer disco, e a pessoa vê e pode pular. O que der errado deixa
tudo como estava, e a instalação segue com o instalador do pendrive.
"""
import json
import os
import re
import shutil
import signal
import subprocess
import tempfile
import threading
from pathlib import Path

FONTE = Path("/etc/apt/sources.list.d/windos.sources")
# Fica na pasta do instalador, que some quando ele fecha: uma vez por abertura, para uma versão ruim não virar um círculo.
FEITO = Path("/run/windos-instalador/atualizado.json")
ESPERA = 120

# fase: "" (não se aplica), procurando, baixando, instalando, pronta, em-dia, pulada, velha ou sem
agora = {"fase": "", "versao": "", "nova": "", "antes": "", "tamanho": 0}
trava = threading.Lock()
processo = None
parar = False
quem = None


class Parou(Exception):
    pass


def instalada(pacote="windos-instalador"):
    return subprocess.run(["dpkg-query", "-W", "-f", "${Version}", pacote], capture_output=True, text=True).stdout


def rodar(comando, pode_pular=True):
    """Devolve se deu certo e o que ele escreveu. Quem pula interrompe o que só lê ou baixa, nunca o que instala."""
    global processo
    with trava:
        if parar:
            raise Parou
        p = subprocess.Popen(comando, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True,
                             env=os.environ | {"LC_ALL": "C.UTF-8", "DEBIAN_FRONTEND": "noninteractive"})
        processo = p if pode_pular else None
    try:
        saida = p.communicate(timeout=ESPERA if pode_pular else None)[0]
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGTERM)
        try:
            saida = p.communicate(timeout=10)[0]
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            saida = p.communicate()[0]
        saida += "\ndemorou demais"
    with trava:
        processo = None
        if parar:
            raise Parou
    if p.returncode:
        print(f"novidade: {' '.join(comando[-3:])}: {saida[-1500:]}", flush=True)
    return p.returncode == 0, saida


def fase(qual, **mais):
    with trava:
        if parar:
            raise Parou
        agora.update(mais, fase=qual)


def trabalhar(pasta):
    (pasta / "fontes").mkdir()
    (pasta / "fontes" / FONTE.name).symlink_to(FONTE)
    # Só a nossa fonte, em uma lista à parte: as do sistema continuam como estão.
    apt = ["apt-get", "-q", "-y", "-o", "Dir::Etc::sourcelist=/dev/null", "-o", f"Dir::Etc::sourceparts={pasta}/fontes", "-o", f"Dir::State::lists={pasta}/listas",
           "-o", "Dir::Cache::pkgcache=", "-o", "Dir::Cache::srcpkgcache=", "-o", f"Dir::Cache::archives={pasta}/pacotes",
           "-o", "Acquire::Retries=1", "-o", "Acquire::http::Timeout=20", "-o", "Acquire::https::Timeout=20", "-o", "APT::Update::Error-Mode=any",
           "-o", "DPkg::Lock::Timeout=30", "-o", "Dpkg::Options::=--force-confnew", "--no-install-recommends"]
    for lugar in ("listas", "pacotes"):
        (pasta / lugar / "partial").mkdir(parents=True)
    if not rodar([*apt, "update"])[0]:
        return fase("sem")
    certo, politica = rodar(["apt-cache", *apt[3:-1], "policy", "windos-instalador"])
    if not certo:
        return fase("sem")
    nova = re.search(r"Candidate: (\S+)", politica)
    if not nova or subprocess.run(["dpkg", "--compare-versions", nova[1], "gt", agora["versao"]]).returncode:
        return fase("em-dia")
    # A janela é compilada: se a nova pedir um Qt que este pendrive não tem, o instalador novo entra com a daqui.
    for pacotes in (["windos-instalador", "windos-janela"], ["windos-instalador"]):
        serve, lista = rodar([*apt, "--print-uris", "install", *pacotes])
        if serve:
            break
    else:
        return fase("velha", nova=nova[1])
    fase("baixando", nova=nova[1], tamanho=sum(int(n) for n in re.findall(r"^'\S+' \S+ (\d+)", lista, re.M)))
    if not rodar([*apt, "--download-only", "install", *pacotes])[0]:
        return fase("sem")
    fase("instalando")
    if not rodar([*apt, "--no-download", "install", *pacotes], pode_pular=False)[0]:
        return fase("sem")
    FEITO.write_text(json.dumps({"antes": agora["versao"]}))
    # Este o windos-instalador apaga ao passar a vez para a versão nova dele mesmo.
    FEITO.with_name("trocado").touch()
    fase("pronta")


def procurar(_=None):
    """Chamada quando há internet na tela dela. Só começa se ainda não procurou, ou se da outra vez a rede falhou."""
    global parar, quem
    with trava:
        if agora["fase"] not in ("", "sem") or quem and quem.is_alive():
            return dict(agora)
        agora["versao"] = instalada()
        if not FONTE.exists() or not agora["versao"]:
            return dict(agora)
        if FEITO.exists():
            agora.update(fase="em-dia", antes=json.loads(FEITO.read_text())["antes"])
            return dict(agora)
        agora["fase"], parar = "procurando", False

    def tudo():
        pasta = Path(tempfile.mkdtemp(prefix="windos-novidade-", dir="/var/tmp"))
        # O apt baixa como "_apt", que precisa chegar até aqui.
        pasta.chmod(0o755)
        try:
            trabalhar(pasta)
        except Parou:
            pass
        except Exception as e:  # noqa: BLE001 - nada daqui pode impedir de instalar
            print(f"novidade: {e!r}", flush=True)
            with trava:
                agora["fase"] = "sem"
        finally:
            shutil.rmtree(pasta, ignore_errors=True)
    quem = threading.Thread(target=tudo, daemon=True)
    quem.start()
    return dict(agora)


def pular(d):
    """A pessoa não quis esperar, ou a tela viu a conexão cair: aí, se ela voltar, procura de novo."""
    global parar
    with trava:
        if agora["fase"] in ("procurando", "baixando"):
            agora["fase"], parar = "sem" if d.get("caiu") else "pulada", True
            if processo and processo.poll() is None:
                os.killpg(processo.pid, signal.SIGTERM)
        return dict(agora)


LER = {"/novidade": lambda _: dict(agora)}
MANDAR = {"/novidade/procurar": procurar, "/novidade/pular": pular}
