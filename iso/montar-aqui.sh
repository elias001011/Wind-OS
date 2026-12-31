#!/bin/sh
# Monta a ISO do Wind OS neste computador, em um Ubuntu 24.04 ou mais novo, Linux Mint 22 ou Debian 13.
#
#   sudo sh iso/montar-aqui.sh
#
# Instala as ferramentas que faltarem, baixa os pacotes do Debian e da Brave e deixa a ISO na pasta de onde foi chamado.
# Não mexe em disco nem em partição. O trabalho fica em /var/tmp/windos-iso, e sai no fim.
set -e
cd "$(dirname "$0")/.."
[ "$(id -u)" = 0 ] || { echo "Rode com sudo: sudo sh iso/montar-aqui.sh" >&2; exit 1; }
[ "$(dpkg --print-architecture)" = amd64 ] || { echo "Só funciona em um computador de 64 bits (amd64)." >&2; exit 1; }
trabalho=/var/tmp/windos-iso
exec 9> /run/windos-montar.trava
flock -n 9 || { echo "Já há uma montagem em andamento." >&2; exit 1; }
livre=$(df --output=avail -BG /var/tmp | tail -n 1 | tr -dc 0-9)
[ "$livre" -ge 12 ] || { echo "Faltam uns $((12 - livre)) GB livres para montar." >&2; exit 1; }
ls dist/wind_*_amd64.deb >/dev/null 2>&1 || { echo "Falta o pacote da Wind em dist/." >&2; exit 1; }

falta=
for p in mmdebstrap debian-archive-keyring squashfs-tools xorriso mtools dosfstools attr rsync; do
    dpkg-query -W -f '${db:Status-Status}' "$p" 2>/dev/null | grep -qx installed || falta="$falta $p"
done
if [ -n "$falta" ]; then
    echo "Instalando:$falta"
    apt-get update -q
    # shellcheck disable=SC2086
    apt-get install -q -y --no-install-recommends $falta
fi

echo "Montando. O andamento completo fica em $PWD/montar.log"
bash iso/montar.sh "$trabalho" > montar.log 2>&1 &
quem=$!
trap 'echo; echo "Parando."; kill $quem 2>/dev/null; wait $quem 2>/dev/null; exit 130' INT TERM HUP
while kill -0 $quem 2>/dev/null; do
    passo=$(sed -n 's/^== \(.*\) (.*/\1/p' montar.log | tail -n 1)
    [ "$passo" = "${antes:-}" ] || { [ -z "$passo" ] || echo "  $passo"; antes=$passo; }
    sleep 2
done
wait $quem || { echo "Parou no meio. O motivo está nas últimas linhas:" >&2; tail -n 15 montar.log >&2; exit 1; }
trap - INT TERM HUP
# A montagem terminou: só remover a pasta marcada pelo próprio montador.
. iso/pasta.sh
if [ -f "$trabalho/.windos-iso-workdir" ] && validar_pasta_iso "$trabalho" >/dev/null; then
    rm -rf --one-file-system "$trabalho"
fi
iso=$(ls -t dist/wind-os-*-amd64.iso | head -n 1)
mv "$iso" .
iso=${iso#dist/}
sha256sum "$iso" > "$iso.sha256"
[ -z "${SUDO_UID:-}" ] || chown "$SUDO_UID:${SUDO_GID:-$SUDO_UID}" "$iso" "$iso.sha256" montar.log
echo "Pronto: $PWD/$iso"
