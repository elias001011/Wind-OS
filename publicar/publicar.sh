#!/bin/bash
# Assina os pacotes prontos em dist/ e cria a release com eles e o repositório apt. Chamado pela ação do GitHub.
#
#   WIND_CHAVE=<chave secreta> publicar/publicar.sh
#
# A versão é a do arquivo VERSAO, e a tag nasce junto da release. A release começa como rascunho e só aparece quando
# todos os arquivos já subiram, então ninguém pega metade. Uma versão com "-" (0.3.0-beta.1) vira pré-lançamento: não
# chega a quem atualiza, só a quem baixar à mão.
set -euo pipefail
cd "$(dirname "$0")/.."
tag="v$(cat VERSAO)"
[ -n "${WIND_CHAVE:-}" ] || { echo "Falta o segredo WIND_CHAVE. Veja publicar/LEIA-ME.md." >&2; exit 1; }
[ -s publicar/wind.asc ] || { echo "Falta a chave pública publicar/wind.asc. Veja publicar/LEIA-ME.md." >&2; exit 1; }
! gh release view "$tag" >/dev/null 2>&1 || { echo "A versão $tag já saiu. Aumente o número em VERSAO." >&2; exit 1; }

t=$(mktemp -d)
export GNUPGHOME="$t/gpg"
trap 'gpgconf --kill all 2>/dev/null || true; rm -rf "$t"' EXIT
mkdir -m700 "$GNUPGHOME"
gpg --batch --quiet --import <<<"$WIND_CHAVE"
unset WIND_CHAVE

mkdir "$t/antes"
anterior=$(gh release list --exclude-drafts --exclude-pre-releases --limit 1 --json tagName --jq '.[].tagName')
[ -z "$anterior" ] || gh release download "$anterior" --pattern '*.deb' --dir "$t/antes"
publicar/juntar.sh "$t/pacotes" "$t/antes"
publicar/repositorio.sh WindOS "$t/release" "$t"/pacotes/*.deb

# Confere com a chave pública que vai no pacote, como o apt de cada pessoa vai fazer.
gpg --dearmor < publicar/wind.asc > "$t/publica.gpg"
gpgv --keyring "$t/publica.gpg" --output /dev/null "$t/release/InRelease" ||
    { echo "A chave do segredo não é a de publicar/wind.asc." >&2; exit 1; }

if [ -n "$anterior" ]; then git log --format='- %s' "$anterior..HEAD"; else echo "Primeira versão publicada."; fi > "$t/notas"
tipo=(--latest)
case "$tag" in *-*) tipo=(--prerelease --latest=false) ;; esac
gh release create "$tag" "$t/release"/* --target "$(git rev-parse HEAD)" --draft --title "Wind OS ${tag#v}" --notes-file "$t/notas"
gh release edit "$tag" --draft=false "${tipo[@]}"
