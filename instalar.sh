#!/bin/sh
# Transforma um Debian Testing em Wind OS. Usa os pacotes de dist/ (./empacotar.sh faz os do Wind OS; o da Wind vem de
# https://github.com/elias001011/Wind-DE e também vai em dist/).
#
#   sudo ./instalar.sh [--sem APLICATIVO]... [--sem-aplicativos] [--jogos] [--com APLICATIVO[:ORIGEM]]...
#
# Não apaga nada do que já existe: outro ambiente que estiver instalado continua na tela de entrada.
set -e
cd "$(dirname "$0")"
sem=""; com=""; basicos=sim; jogos=nao
while [ $# -gt 0 ]; do
    case "$1" in
    --sem) sem="$sem --sem $2"; shift 2 ;;
    --com) com="$com $2"; shift 2 ;;
    --sem-aplicativos) basicos=nao; shift ;;
    --jogos) jogos=sim; shift ;;
    *) sed -n '2,7s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
    esac
done
[ "$(id -u)" = 0 ] || { echo "Rode com sudo." >&2; exit 1; }
. /etc/os-release
case "$ID:$VERSION_CODENAME" in
debian:forky | debian:sid | windos:*) ;;
*) echo "O Wind OS precisa do Debian Testing (forky). Aqui é ${PRETTY_NAME:-outro sistema}." >&2; exit 1 ;;
esac
[ "$(dpkg --print-architecture)" = amd64 ] || { echo "O Wind OS só existe para amd64." >&2; exit 1; }
for p in base ajustes aplicativos copia sistema wind ambiente windows jogos; do
    set -- dist/windos-${p}_*.deb
    [ -f "$1" ] || { echo "Falta $1. Rode ./empacotar.sh antes." >&2; exit 1; }
done
set -- dist/wind_*_amd64.deb
[ $# = 1 ] && [ -f "$1" ] || { echo "Falta um pacote da Wind (wind_<versão>_amd64.deb) em dist/." >&2; exit 1; }

export DEBIAN_FRONTEND=noninteractive
# O firmware de Wi-Fi e de vídeo do Debian fica em uma parte separada do repositório, que nem toda instalação liga.
if ! apt-cache policy firmware-amd-graphics amd64-microcode | grep -q 'Candidate: [0-9]'; then
    cat > /etc/apt/sources.list.d/windos-debian.sources <<'F'
# Firmware e programas que o Debian distribui à parte. Posto pelo instalador do Wind OS.
Types: deb
URIs: https://deb.debian.org/debian
Suites: testing
Components: contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
F
fi
apt-get -q update
apt() { apt-get -q -y -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold "$@"; }
apt --no-remove full-upgrade
apt --no-remove install --no-install-recommends ./dist/windos-base_*.deb ./dist/windos-ajustes_*.deb ./dist/windos-aplicativos_*.deb ./dist/windos-copia_*.deb \
    ./dist/windos-sistema_*.deb ./dist/windos-wind_*.deb ./dist/windos-ambiente_*.deb ./dist/wind-wallpapers-wilma_*.deb ./dist/windos-windows_*.deb ./dist/windos-boas-vindas_*.deb ./dist/wind_*_amd64.deb
# Quem está neste grupo deixa os jogos pedirem desempenho máximo sem digitar senha.
[ -z "$SUDO_USER" ] || [ "$SUDO_USER" = root ] || usermod -aG gamemode "$SUDO_USER"
if [ $jogos = sim ]; then
    dpkg --add-architecture i386
    apt-get -q update
    apt --no-remove install --no-install-recommends ./dist/windos-jogos_*.deb
fi
[ $basicos = sim ] && lista="--basicos $sem" || lista=""
# shellcheck disable=SC2086
[ -z "$lista$com" ] || windos-aplicativos instalar $lista $com
echo "Pronto. Reinicie para entrar no Wind OS."
