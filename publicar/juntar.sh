#!/bin/bash
# Escolhe os pacotes de uma release: os novos de dist/ e, de cada um, também a versão anterior.
#
#   publicar/juntar.sh <pasta de saída> <pasta com os pacotes da release anterior>
#
# Quem leu a lista logo antes da troca ainda consegue baixar o que ela dizia. Um pacote que não mudou de versão vai com o
# arquivo que já estava publicado: dois arquivos diferentes com o mesmo número confundem o apt.
set -euo pipefail
cd "$(dirname "$0")/.."
saida="$1" antes="$2"
mkdir -p "$saida"
campo() { dpkg-deb -f "$1" "$2"; }
declare -A velho
for d in "$antes"/*.deb; do
    [ -e "$d" ] || continue
    p=$(campo "$d" Package)
    [ -z "${velho[$p]:-}" ] || dpkg --compare-versions "$(campo "$d" Version)" gt "$(campo "${velho[$p]}" Version)" || continue
    velho[$p]=$d
done
for p in windos-base windos-sistema windos-boas-vindas windos-windows; do
    ls dist/"${p}"_*.deb >/dev/null 2>&1 || { echo "Falta $p em dist/." >&2; exit 1; }
done
n=0
for d in dist/*.deb; do
    p=$(campo "$d" Package)
    # A Wind tem a release dela, e estes dois só existem no pendrive.
    case "$p" in wind | windos-instalador | windos-janela) continue ;; esac
    a=${velho[$p]:-}
    if [ -n "$a" ]; then
        cp "$a" "$saida/"
        v=$(campo "$a" Version)
        dpkg --compare-versions "$(campo "$d" Version)" ge "$v" || { echo "$p andou para trás: $v já saiu." >&2; exit 1; }
        [ "$(campo "$d" Version)" != "$v" ] || { echo "$p continua na $v"; continue; }
    fi
    cp "$d" "$saida/"
    n=$((n + 1))
done
[ $n -gt 0 ] || { echo "Nenhum pacote com versão nova." >&2; exit 1; }
