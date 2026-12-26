#!/bin/bash
# Compara o que o app traz com o que o ntfs-3g leu, em discos com blocos de vários tamanhos.
#   ler.sh PROGRAMA REGISTRO-BASE
export LANGUAGE= LC_ALL= LANG=pt_BR.UTF-8   # o nome do papel de parede muda com o idioma
prog=$1; base=$2; aqui=$(cd "$(dirname "$0")" && pwd); t=$(mktemp -d); erros=0
certo() { if [ "$2" = "$3" ]; then echo "ok     $1"; else echo "ERRO   $1: esperava \"$3\", veio \"$2\""; erros=$((erros + 1)); fi; }
um() {
    c=$1; img=$t/$c.img; to=$t/$c
    CLUSTER=$c "$aqui/windows-falso.sh" "$img" "$base" 3G >/dev/null
    antes=$(sha256sum < "$img"); mkdir -p "$to/config/BraveSoftware/Brave-Origin"
    "$prog" --imagem "$img" "$to" > "$to.txt" 2>&1
    certo "$c: a imagem não mudou" "$(sha256sum < "$img")" "$antes"
    # Dos nomes do Windows para as pastas de chegada.
    sed -e 's|  OneDrive/Documentos/|  Documents/ana/|; s|  OneDrive/Imagens/|  Pictures/ana/|; s|  OneDrive/|  OneDrive/ana/|; t; s|  \([A-Z][a-z]*\)/|  \1/ana/|' "$img.somas" |
        # O nome de 200 "ç" passa dos 255 bytes do Linux e chega cortado.
        sed "s|$(printf 'ç%.0s' $(seq 200)).txt|$(printf 'ç%.0s' $(seq 125)).txt|" | grep -v -e desktop.ini -e '~\$aberto' -e atalho.lnk > "$to.somas"
    certo "$c: tudo igual" "$(cd "$to" && sha256sum --quiet -c "$to.somas" 2>&1 | head -5)" ""
    certo "$c: nem mais, nem menos" "$(cd "$to" && find Documents Pictures Music Videos Desktop Downloads OneDrive -type f | grep -v bruno | grep -vc 'Papel de parede')" "$(wc -l < "$to.somas")"
    certo "$c: só a nuvem ficou" "$(grep -c faltou "$to.txt") $(grep -c 'faltou Away' "$to.txt")" "2 2"
    certo "$c: data do arquivo" "$(stat -c %y "$to/Pictures/ana/foto.jpg" | cut -c1-21)" "$(TZ=UTC date -d '2019-03-04 05:06:07.5' '+%F %T.%N' | cut -c1-21)"
    certo "$c: três navegadores" "$(python3 -I -c 'import json,sys; b=json.load(open(sys.argv[1]))["roots"]["bookmark_bar"]["children"]; print([x["name"] for x in b])' "$to/config/BraveSoftware/Brave-Origin/Default/Bookmarks")" "['chrome', 'Estudo', 'segundo', 'Edge', 'Firefox']"
    certo "$c: nada de senha nem histórico" "$(grep -rl -e segredo -e 'visitado.example' "$to" | head -1)" ""
    # Outra vez: nada se repete.
    "$prog" --imagem "$img" "$to" > "$to.2.txt" 2>&1
    certo "$c: a segunda vez não copia" "$(grep -o 'vieram 0' "$to.2.txt")" "vieram 0"
}
for c in 512 1024 4096 65536; do um $c > "$t/$c.saida" & done; wait
cat "$t"/*.saida; erros=$(cat "$t"/*.saida | grep -c ERRO)
rm -rf "$t"; echo "erros: $erros"; [ "$erros" = 0 ]
