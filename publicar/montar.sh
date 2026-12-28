#!/bin/sh
# Compila, testa e empacota o Wind OS dentro de um contêiner limpo do Debian Testing. Chamado pela ação do GitHub.
# Aqui não entra a chave de assinatura nem senha nenhuma.
set -e
cd "$(dirname "$0")/.."
export DEBIAN_FRONTEND=noninteractive
apt-get -q update
apt-get -q -y install --no-install-recommends build-essential ca-certificates cargo dpkg-dev pkg-config python3 xz-utils \
    libgtk-4-dev libgtk4-layer-shell-dev qt6-base-dev
for p in boas-vindas aplicativos-windows; do (cd "$p" && cargo test --locked); done
rm -f dist/*.deb
./empacotar.sh
(cd aplicativos-windows && ./empacotar.sh)
