#!/bin/bash
# Compara o que o app traz de outros Linux com o que está lá, em cada formato de disco.
#   ler-linux.sh PROGRAMA
# Precisa de root, mke2fs, mkfs.btrfs, lvm2, sqlite3 e de montar discos em arquivo (loop).
export LANGUAGE= LC_ALL= LANG=pt_BR.UTF-8
prog=$1; aqui=$(cd "$(dirname "$0")" && pwd); t=$(mktemp -d); m=$t/m; mkdir "$m"
certo() { if [ "$2" = "$3" ]; then echo "ok     $1"; else echo "ERRO   $1: esperava \"$3\", veio \"$2\""; fi; }
falso() { "$aqui/linux-falso.sh" "$@"; }

# Uma árvore só, que serve a todos os formatos.
a=$t/arvore; mkdir -p "$a/raiz" "$a/home"; falso sistema "$a/raiz" "Linux Exemplo" 1; falso pessoal "$a/home" ana 1000; falso pessoal "$a/home" bia 1001

confere() { # NOME IMAGEM...
    n=$1; shift; to=$t/veio-$n; antes=$(cat "$@" | sha256sum); mkdir -p "$to/config/BraveSoftware/Brave-Origin"
    "$prog" --imagem "$to" "$@" > "$to.txt" 2>&1
    certo "$n: os discos não mudaram" "$(cat "$@" | sha256sum)" "$antes"
    for c in ana bia; do
        sed "s|  Documentos/|  Documents/$c/|; s|  Imagens/|  Pictures/$c/|; s|  Músicas/|  Music/$c/|; s|  Área de trabalho/|  Desktop/$c/|; s|  Downloads/|  Downloads/$c/|; t; s|  |  Others/$c/|" "$a/$c.somas"
    done > "$to.somas"
    # Um arquivo com buracos no ext2 e no ext3: a ext4-view não lê, e o app avisa em vez de trazer errado.
    case $n in ext2 | ext3) certo "$n: o que não dá para ler é avisado" "$(grep -c 'faltou Read .*buraco.raw' "$to.txt")" 2; sed -i '/buraco.raw/d' "$to.somas";; esac
    certo "$n: tudo igual" "$(cd "$to" && sha256sum --quiet -c "$to.somas" 2>&1 | head -5)" ""
    certo "$n: nem mais, nem menos" "$(cd "$to" && find Documents Pictures Music Desktop Downloads Others -type f | wc -l)" "$(wc -l < "$to.somas")"
    certo "$n: os atalhos e as chaves são avisados" "$(grep -c 'faltou Link' "$to.txt") $(grep -c 'faltou Secret' "$to.txt")" "6 2"
    certo "$n: nenhum segredo veio" "$(grep -rl -e segredo -e visitado.example "$to" | head -1)" ""
    certo "$n: nada fica como programa" "$(find "$to" -type f -perm /111 | head -1)$(find "$to" -type l | head -1)" ""
    certo "$n: data do arquivo" "$(stat -c %y "$to/Pictures/ana/foto.jpg" 2>/dev/null | cut -c1-19)" "$(date -d '2019-03-04 05:06:07 UTC' '+%F %T')"
    certo "$n: os vídeos estão em outro lugar" "$(grep -c 'Videos.*Fica fora da pasta' "$to.txt")" 2
    certo "$n: favoritos" "$(python3 -I -c 'import json,sys; b=json.load(open(sys.argv[1]))["roots"]["bookmark_bar"]["children"]; print(sorted(x["name"] for x in b))' "$to/config/BraveSoftware/Brave-Origin/Default/Bookmarks" 2>&1 | tail -1)" "${FAV:-x}"
    "$prog" --imagem "$to" "$@" > "$to.2.txt" 2>&1
    certo "$n: a segunda vez não copia" "$(grep -o 'vieram 0' "$to.2.txt")" "vieram 0"
    # Outra foto com o mesmo nome, tamanho e data não pode ficar para trás.
    f=$to/Pictures/ana/foto; soma=$(sha256sum < "$f.jpg"); d=$(stat -c %y "$f.jpg"); printf 'xxxx' | dd of="$f.jpg" bs=1 seek=100000 conv=notrunc status=none; touch -d "$d" "$f.jpg"
    "$prog" --imagem "$to" "$@" > "$to.3.txt" 2>&1
    certo "$n: mesmo nome, outra foto" "$(sha256sum < "$f (do $SISTEMA).jpg") $(grep -o 'vieram 1 ' "$to.3.txt")" "$soma vieram 1 "
    certo "$n: o nome do sistema" "$(sed -n 's/^pasta \(.*\)\/ana Documents.*/\1/p' "$to.txt")" "$SISTEMA"
}
imagem() { truncate -s "$2" "$1"; }

ext() { # NOME TIPO OPÇÕES: raiz e /home em partições separadas, ou só a de /home
    imagem "$t/$1-home.img" 400M; mke2fs -q -t "$2" $3 -d "$a/home" "$t/$1-home.img" 2>/dev/null
    u=$(blkid -p -s UUID -o value "$t/$1-home.img"); cp -a "$a/raiz" "$t/$1-raiz"; printf '/dev/x / ext4 defaults 0 1\nUUID=%s /home %s defaults 0 2\n' "$u" "$2" > "$t/$1-raiz/etc/fstab"
    imagem "$t/$1-raiz.img" 60M; mke2fs -q -t "$2" -d "$t/$1-raiz" "$t/$1-raiz.img" 2>/dev/null
}
junto() { cp -a "$a/raiz" "$1"; rmdir "$1/home"; cp -a "$a/home" "$1/home"; }
btr() { # NOME COMPRESSÃO SUB-RAIZ SUB-HOME
    imagem "$t/$1.img" 900M; mkfs.btrfs -q "$t/$1.img" >/dev/null 2>&1; mkdir "$m/$1"; mount -o loop,compress-force="$2" "$t/$1.img" "$m/$1" || return
    btrfs -q subvolume create "$m/$1/$3" >/dev/null; btrfs -q subvolume create "$m/$1/$4" >/dev/null
    cp -a "$a/raiz/." "$m/$1/$3/"; cp -a --sparse=always "$a/home/." "$m/$1/$4/"
    printf 'UUID=%s / btrfs subvol=%s 0 0\nUUID=%s /home btrfs subvol=/%s,compress=%s 0 0\n' "$(blkid -p -s UUID -o value "$t/$1.img")" "$3" "$(blkid -p -s UUID -o value "$t/$1.img")" "$4" "$2" > "$m/$1/$3/etc/fstab"
    umount "$m/$1"
}
FAV="['Chrome', 'Firefox', 'chrome']" SISTEMA="Linux Exemplo"
ext ext4 ext4 "" & ext ext4-1k ext4 "-b 1024" & ext ext3 ext3 "" & ext ext2 ext2 "" &
junto "$t/junto"; imagem "$t/junto.img" 500M; mke2fs -q -t ext4 -d "$t/junto" "$t/junto.img" &
btr btrfs-zstd zstd @ @home & btr btrfs-zlib zlib root home & btr btrfs-lzo lzo @ @home & btr btrfs-sem no root home &
wait
um() { confere "$@" > "$t/saida-$1"; }
for x in ext4 ext4-1k ext3 ext2; do um $x "$t/$x-raiz.img" "$t/$x-home.img" & done
um junto "$t/junto.img" &
for x in zstd zlib lzo sem; do um btrfs-$x "$t/btrfs-$x.img" & done
# Dentro de um LVM, com a raiz em dois pedaços.
"$aqui/linux-lvm.sh" "$t/lvm.img" "$t/ext4-raiz.img" "$t/ext4-home.img" 2>/dev/null; um lvm "$t/lvm.img" &
# Só a partição das pastas pessoais, sem o sistema.
(SISTEMA=Linux um so-home "$t/ext4-home.img") &
wait
cat "$t"/saida-*; erros=$(cat "$t"/saida-* | grep -c ERRO)
[ -n "$GUARDAR" ] && { echo "$t"; exit; }
rm -rf "$t"; echo "erros: $erros"; [ "$erros" = 0 ]
