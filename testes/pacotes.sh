#!/bin/bash
# Confere os pacotes depois do instalar.sh. Roda como administrador dentro de um Debian Testing descartável:
# ele remove e reinstala pacotes.
[ "${WINDOS_TESTE_DESCARTAVEL:-}" = 1 ] && [ "$(id -u)" = 0 ] && systemd-detect-virt --quiet || {
    echo "Este teste remove pacotes: use uma VM/contêiner descartável como root, com WINDOS_TESTE_DESCARTAVEL=1." >&2; exit 2
}
cd "$(dirname "$0")/.." || exit 1
saida=$(mktemp)
trap 'rm -f "$saida"' EXIT
falhas=0
certo() { # <o que> <comando...>
    local o="$1"; shift
    if "$@" >"$saida" 2>&1; then echo "ok    $o"; else echo "FALHA $o"; sed 's/^/      /' "$saida" | head -5; falhas=$((falhas + 1)); fi
}
errado() { local o="$1"; shift; certo "$o" bash -c '! "$@"' _ "$@"; }
nome() { (. /etc/os-release; [ "$ID/$ID_LIKE/$PRETTY_NAME" = "$1" ]); }
quieto() { apt-get -q -y "$@" >/dev/null 2>&1; }

certo "todos os pacotes inteiros" bash -c '[ -z "$(dpkg --audit)" ] && dpkg-query -W windos-{base,ajustes,aplicativos,sistema,wind} wind-wallpapers-wilma wind'
certo "o sistema se chama Wind OS" nome "windos/debian/Wind OS"
quieto install --reinstall base-files
certo "e continua depois de o Debian atualizar o base-files" nome "windos/debian/Wind OS"
certo "scripts que perguntam a versão do Debian ainda acham" grep -q forky /etc/debian_version

certo "o GameMode só abre quando um jogo chama" bash -c '[ -f /usr/share/dbus-1/services/com.feralinteractive.GameMode.service ] && ! systemctl --global is-enabled --quiet gamemoded.service'
certo "o apt não procura nada sozinho" bash -c '[ "$(apt-config shell x APT::Periodic::Enable)" = "x='"'0'"'" ]'
for t in apt-daily apt-daily-upgrade man-db e2scrub_all; do
    certo "$t.timer parado" bash -c "[ \"\$(systemctl is-enabled $t.timer)\" = masked ]"
done
errado "nada de unattended-upgrades ou snap" bash -c 'dpkg-query -W -f "\${db:Status-Status}\n" unattended-upgrades snapd 2>/dev/null | grep -qx installed'
certo "o fwupd não procura firmware sozinho" bash -c '[ "$(systemctl is-enabled fwupd-refresh.timer)" != enabled ]'
certo "impressão e rede local dormem até alguém chamar" bash -c '
    dpkg-query -W -f "\${db:Status-Status}" cups 2>/dev/null | grep -qx installed || exit 0
    for s in cups.service avahi-daemon.service; do [ "$(systemctl is-enabled $s)" != enabled ] || exit 1; done
    systemctl is-enabled --quiet cups.socket && grep -qx "PreserveJobFiles No" /etc/cups/cupsd.conf'

certo "a tela de entrada é a do greetd" bash -c 'systemctl is-enabled greetd && [ "$(basename "$(readlink /etc/systemd/system/display-manager.service)")" = greetd.service ]'
certo "a configuração dela existe" bash -c 'python3 -c "import tomllib;c=tomllib.load(open(\"/usr/share/windos/login/greetd.toml\",\"rb\"));import os;assert os.path.exists(\"/etc/pam.d/\"+c[\"general\"][\"service\"])"'
certo "os padrões dos aplicativos apontam para arquivos que existem" bash -c '
    for d in $(sed -n "s/.*=//p" /usr/share/applications/wind-mimeapps.list | sort -u); do
        [ -e /usr/share/applications/$d ] || [ $d = brave-origin.desktop ] || { echo falta $d; exit 1; }
    done'
certo "ajustes do GNOME válidos" glib-compile-schemas --strict --dry-run /usr/share/glib-2.0/schemas

ligados="$(windos-ajustes | awk '$2=="ligado"{print $1}' | tr '\n' ' ')"
certo "vêm ligados: zram discos pendrive ntsync mapas" [ "$ligados" = "zram discos pendrive ntsync mapas " ]
for a in $(windos-ajustes | awk '{print $1}'); do
    antes="$(windos-ajustes | awk -v a="$a" '$1==a{print $2}')"
    [ "$antes" = ligado ] && ida=desligar volta=ligar || { ida=ligar; volta=desligar; }
    windos-ajustes $ida "$a" >/dev/null
    errado "$ida $a muda" bash -c "windos-ajustes | grep -q '^$a *$antes '"
    for f in $(find /etc -lname '/usr/share/windos/ajustes/*'); do certo "  $f aponta para um arquivo" [ -s "$f" ]; done
    windos-ajustes $volta "$a" >/dev/null
    certo "$volta $a desfaz" bash -c "windos-ajustes | grep -q '^$a *$antes ' && ! find /etc -lname '/usr/share/windos/ajustes/*' -o -lname /dev/null -path '*windos*' | grep -q ."
done
certo "regras de disco válidas" udevadm verify --no-style /usr/lib/udev/rules.d/*windos*
errado "ajuste que não existe é recusado" windos-ajustes ligar nada

certo "o catálogo bate com os repositórios" windos-aplicativos conferir
certo "todo básico que está no Debian foi achado" python3 - <<'P'
import json
c = json.load(open("/var/lib/windos/catalogo.json"))
ruins = [n for n, a in c.items() for o in a["origens"] if a["grupo"] == "basico" and o["tipo"] == "debian" and not (o["disponivel"] and o["versao"] and o["baixa"])]
assert not ruins, ruins
P
errado "pacote de origem errada é recusado" bash -c '
    d=$(mktemp -d); cp -r /usr/share/windos/. $d; printf "[x]\ngrupo=\"basico\"\nnome=\"x\"\nfuncao=\"x\"\napt=[\"nemo\"]\nrepositorio=\"brave\"\n" > $d/catalogo/aplicativos.toml
    WINDOS_DADOS=$d WINDOS_GUARDADO=$d/c.json windos-aplicativos conferir'
errado "nome fora do catálogo é recusado" windos-aplicativos instalar nada
errado "origem que o aplicativo não tem é recusada" windos-aplicativos instalar arquivos:flathub

# Por último, porque desmonta o sistema.
quieto purge windos-base
certo "sem os nossos pacotes, volta a ser Debian" bash -c '. /etc/os-release; [ $ID = debian ] && grep -q Debian /etc/issue && [ -z "$(dpkg -V base-files)" ]'
echo; [ $falhas = 0 ] && echo "Tudo certo." || { echo "$falhas falhas."; exit 1; }
