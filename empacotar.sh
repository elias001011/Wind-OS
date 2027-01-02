#!/bin/sh
# Monta os pacotes do Wind OS em dist/. Quase todos são textos, regras e listas de
# dependências. O que precisa ser compilado traz um "compilar".
#
#   ./empacotar.sh [pacote]...
#
# SUFIXO="~teste" marca os pacotes de uma ISO de teste: para o apt, 0.4.0~teste vem antes da 0.4.0, e quem instalou o
# teste recebe a versão lançada como qualquer atualização.
set -e
cd "$(dirname "$0")"
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir -p dist
[ $# -gt 0 ] || set -- $(ls pacotes)
for p in "$@"; do
    # Quem quase nunca muda e é grande tem a própria versão, para não ser baixado de novo a cada release.
    versao=$(cat "pacotes/$p/VERSAO" 2>/dev/null || echo "$(cat VERSAO)$SUFIXO")
    precisa="cargo libgtk-4-dev"
    [ $p != windos-janela ] || precisa="g++ qt6-base-dev"
    if [ -x "pacotes/$p/compilar" ] && ! { command -v "${precisa% *}" && pkg-config --exists "$([ $p = windos-janela ] && echo Qt6Widgets || echo gtk4)"; } >/dev/null 2>&1; then
        # Sem o que é preciso para compilar, serve o pacote que já estiver em dist/.
        ls dist/"${p}"_*.deb 2>/dev/null || { echo "Para compilar $p falta: $precisa." >&2; exit 1; }
        continue
    fi
    r="$t/$p"
    mkdir -p "$r/DEBIAN" "$r/usr/share/doc/$p"
    [ ! -d "pacotes/$p/raiz" ] || cp -a "pacotes/$p/raiz/." "$r/"
    [ ! -x "pacotes/$p/compilar" ] || "pacotes/$p/compilar" "$r"
    # De onde vêm as versões novas. Só existe depois de criada a chave que assina os pacotes (publicar/LEIA-ME.md).
    if [ "$p" = windos-base ] && [ -s publicar/wind.asc ]; then
        install -Dm644 publicar/wind.asc "$r/usr/share/keyrings/windos.asc"
        install -Dm644 publicar/windos.sources -t "$r/etc/apt/sources.list.d"
    fi
    # O git só guarda "é programa" ou não: as permissões saem daqui, e não de quem baixou o código.
    find "$r" -type d -exec chmod 755 {} +
    find "$r" -type f -perm -u+x -exec chmod 755 {} +
    find "$r" -type f ! -perm -u+x -exec chmod 644 {} +
    {
        echo "Wind OS, https://github.com/elias001011/Wind-OS"
        echo "Copyright (C) 2026 Elias Nunes"
        echo "Licença: GPL-3.0-only. O texto está em /usr/share/common-licenses/GPL-3. O que tiver outra licença está dito abaixo."
        [ ! -f "pacotes/$p/copyright" ] || { echo; cat "pacotes/$p/copyright"; }
    } > "$r/usr/share/doc/$p/copyright"
    # O Qt recusa uma peça feita para um mais novo que ele. Com a versão no pacote, um pendrive antigo fica com a que já tem.
    qt=
    [ "$p" != windos-janela ] || qt=$(pkg-config --modversion Qt6Widgets | cut -d. -f1,2)
    awk -v v="$versao" -v qt="$qt" -v kb="$(du -sk --exclude=DEBIAN "$r" | cut -f1)" '
        qt { sub(/libqt6widgets6/, "libqt6widgets6 (>= " qt ")") }
        { print }
        /^Package:/ { print "Version: " v; print "Maintainer: Wind OS <windos@localhost>"; print "Installed-Size: " kb }
    ' "pacotes/$p/control" > "$r/DEBIAN/control"
    for s in preinst postinst prerm postrm triggers; do
        [ ! -f "pacotes/$p/$s" ] || install -m "$([ $s = triggers ] && echo 644 || echo 755)" "pacotes/$p/$s" "$r/DEBIAN/$s"
    done
    # Arquivos em /etc são da pessoa: uma versão nova não passa por cima do que ela mudou.
    # Os dois "issue" ficam de fora: são desvios de arquivos do Debian, e o dpkg os perderia ao remover o pacote.
    [ ! -d "$r/etc" ] || (cd "$r" && find etc -type f ! -name 'issue*' | sort | sed 's|^|/|') > "$r/DEBIAN/conffiles"
    arq=$(sed -n 's/^Architecture: //p' "pacotes/$p/control")
    rm -f dist/"${p}"_*.deb
    dpkg-deb --root-owner-group -Zxz --build "$r" "dist/${p}_${versao}_${arq}.deb" >/dev/null
    echo "dist/${p}_${versao}_${arq}.deb"
done
