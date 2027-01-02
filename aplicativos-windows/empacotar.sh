#!/bin/sh
# Compila e monta o pacote em ../dist. Precisa de cargo, libgtk-4-dev e libgtk4-layer-shell-dev.
set -e
cd "$(dirname "$0")"
versao=$(cat ../VERSAO)$SUFIXO
alvo=${CARGO_TARGET_DIR:-target}
cargo build --release --locked
r=$(mktemp -d)
trap 'rm -rf "$r"' EXIT
chmod 755 "$r"
cp -a pacote/raiz/. "$r/"
install -Dm755 "$alvo/release/windos-windows" "$r/usr/bin/windos-windows"
ln -s windos-windows "$r/usr/bin/windos-windows-abrir"
mkdir -p "$r/usr/share/windos-windows" "$r/usr/share/doc/windos-windows" "$r/DEBIAN" ../dist
cp -r umu/umu "$r/usr/share/windos-windows/"
find "$r" -name __pycache__ -prune -exec rm -rf {} +
{
    echo "Wind OS, https://github.com/elias001011/Wind-OS"
    echo "Copyright (C) 2026 Elias Nunes"
    echo
    cat pacote/copyright
} > "$r/usr/share/doc/windos-windows/copyright"
find "$r" -type d -exec chmod 755 {} +
find "$r" -type f -exec chmod 644 {} +
chmod 755 "$r/usr/bin/windos-windows"
awk -v v="$versao" -v kb="$(du -sk --exclude=DEBIAN "$r" | cut -f1)" '
    { print }
    /^Package:/ { print "Version: " v; print "Maintainer: Wind OS <windos@localhost>"; print "Installed-Size: " kb }
' pacote/control > "$r/DEBIAN/control"
rm -f ../dist/windos-windows_*.deb
dpkg-deb --root-owner-group -Zxz --build "$r" "../dist/windos-windows_${versao}_amd64.deb" >/dev/null
echo "dist/windos-windows_${versao}_amd64.deb"
