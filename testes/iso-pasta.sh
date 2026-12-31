#!/bin/sh
# Não monta nada nem precisa de root. Exercita a barreira contra limpeza de uma pasta errada.
set -eu
cd "$(dirname "$0")/.."
. iso/pasta.sh
base=$(mktemp -d)
trap 'rm -rf "$base"' EXIT
recusar() { if validar_pasta_iso "$1" >/dev/null 2>&1; then echo "Aceitou caminho inseguro: $1" >&2; exit 1; fi; }
recusar /
recusar "$PWD"
mkdir "$base/vazia" "$base/alheia"
touch "$base/alheia/arquivos"
recusar "$base/alheia"
[ -f "$base/alheia/arquivos" ]
[ "$(validar_pasta_iso "$base/vazia")" = "$base/vazia" ]
echo 'Wind OS ISO workdir' > "$base/vazia/.windos-iso-workdir"
touch "$base/vazia/iso-antiga"
[ "$(validar_pasta_iso "$base/vazia")" = "$base/vazia" ]
ln -s "$base/vazia" "$base/link"
recusar "$base/link"
[ "$(validar_pasta_iso "$base/nova")" = "$base/nova" ]
echo 'Confere a pasta de trabalho da ISO: OK'
