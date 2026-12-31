#!/bin/bash
# Assina os pacotes prontos em dist/ e cria a release com eles e o repositório apt. Chamado pela ação do GitHub.
#
#   WIND_CHAVE=<chave secreta> publicar/publicar.sh <tag>
#
# A release nasce como rascunho e só aparece quando todos os arquivos já subiram, então ninguém pega metade.
# Uma versão com "-" (v0.7.0-beta.1) vira pré-lançamento: não chega a quem atualiza, só a quem baixar à mão.
set -euo pipefail
cd "$(dirname "$0")/.."
. publicar/projeto.sh
tag="$1"
[ -n "${WIND_CHAVE:-}" ] || { echo "Falta o segredo WIND_CHAVE. Veja publicar/LEIA-ME.md." >&2; exit 1; }
[ -s publicar/wind.asc ] || { echo "Falta a chave pública publicar/wind.asc. Veja publicar/LEIA-ME.md." >&2; exit 1; }
shopt -s nullglob
novos=()
read -ra lista <<<"$pacotes"
for p in "${lista[@]}"; do novos+=(dist/$p); done
[ ${#novos[@]} -gt 0 ] || { echo "Nenhum pacote em dist/." >&2; exit 1; }

t=$(mktemp -d)
export GNUPGHOME="$t/gpg"
trap 'gpgconf --kill all 2>/dev/null || true; rm -rf "$t"' EXIT
mkdir -m700 "$GNUPGHOME"
gpg --batch --quiet --import <<<"$WIND_CHAVE"
unset WIND_CHAVE

# Os pacotes da release anterior vão junto: quem leu a lista antes da troca ainda consegue baixar.
# Dos que ela já trazia da vez passada, fica só o mais novo de cada um.
mkdir "$t/antes"
anterior=$(gh release list --exclude-drafts --exclude-pre-releases --limit 1 --json tagName --jq '.[].tagName')
velhos=()
if [ -n "$anterior" ]; then
    gh release download "$anterior" --pattern '*.deb' --pattern 'InRelease' --pattern 'Packages.gz' --dir "$t/antes"
    python3 publicar/verificar-repositorio.py "$t/antes" publicar/wind.asc
    declare -A maior arquivo repetido
    for d in "${novos[@]}"; do repetido[$(dpkg-deb -f "$d" Package)=$(dpkg-deb -f "$d" Version)]=sim; done
    for d in "$t"/antes/*.deb; do
        p=$(dpkg-deb -f "$d" Package) v=$(dpkg-deb -f "$d" Version)
        [ -z "${repetido[$p=$v]:-}" ] || continue
        if [ -z "${maior[$p]:-}" ] || dpkg --compare-versions "$v" gt "${maior[$p]}"; then maior[$p]=$v arquivo[$p]=$d; fi
    done
    velhos=("${arquivo[@]}")
fi
publicar/repositorio.sh "$origem" "$t/release" "${novos[@]}" "${velhos[@]}"

# Confere com a chave pública que vai no pacote, como o apt de cada pessoa vai fazer.
gpg --dearmor < publicar/wind.asc > "$t/publica.gpg"
gpgv --keyring "$t/publica.gpg" --output /dev/null "$t/release/InRelease" ||
    { echo "A chave do segredo não é a de publicar/wind.asc." >&2; exit 1; }

git log --format='- %s' ${anterior:+"$anterior.."}"$tag" > "$t/notas"
tipo=(--latest)
case "$tag" in *-*) tipo=(--prerelease --latest=false) ;; esac
gh release create "$tag" "$t/release"/* --verify-tag --draft --title "$nome ${tag#v}" --notes-file "$t/notas"
gh release edit "$tag" --draft=false "${tipo[@]}"
