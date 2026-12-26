#!/bin/bash
# Faz as pastas de um "outro Linux" de mentira, para testar a leitura. Precisa de root e sqlite3.
#
#   linux-falso.sh sistema PASTA NOME VERSAO    etc, usr e as contas ana e bia
#   linux-falso.sh pessoal PASTA CONTA NUMERO   a pasta pessoal de uma conta
#
# Ao lado de cada pasta pessoal fica NOME.somas: o que tem de chegar, com o sha256 de cada arquivo.
set -e
letras() { head -c "$1" /dev/urandom; }
texto() { yes "linha de texto que se comprime bem, $2" | head -c "$1"; }

sistema() {
    r=$1
    mkdir -p "$r"/{etc,usr/lib,home,root,boot,proc,var}
    printf 'NAME="%s"\nVERSION_ID="%s"\nID=x\n' "$2" "$3" > "$r/usr/lib/os-release"; ln -s ../usr/lib/os-release "$r/etc/os-release"
    printf 'root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana,,,:/home/ana:/bin/bash\nbia:x:1001:1001::/home/bia:/bin/bash\nservico:x:999:999::/var/lib/s:/x\n' > "$r/etc/passwd"
    echo segredo > "$r/root/segredo.txt"
}

pessoal() {
    h=$1/$2; mkdir -p "$h"/{Documentos,Imagens,Músicas,Vídeos,Downloads,"Área de trabalho",Projetos/site,Modelos} "$h"/.config/{autostart,google-chrome/Default} "$h"/{.ssh,.mozilla/firefox/x.default,.local/bin}
    d=$h/Documentos
    printf 'XDG_DESKTOP_DIR="$HOME/Área de trabalho"\nXDG_DOCUMENTS_DIR="$HOME/Documentos"\nXDG_DOWNLOAD_DIR="$HOME/Downloads"\nXDG_MUSIC_DIR="$HOME/Músicas"\nXDG_PICTURES_DIR="$HOME/Imagens"\nXDG_VIDEOS_DIR="/mnt/dados/Vídeos"\n' > "$h/.config/user-dirs.dirs"
    : > "$d/vazio.txt"; echo oi > "$d/pequeno.txt"; letras 700 > "$d/quase.bin"; letras 4096 > "$d/um-bloco.bin"; letras 5000001 > "$d/relatório final (1).pdf"
    echo a > "$d/ação, coração & emoji 🎮.txt"; echo b > "$d/$(printf 'ç%.0s' $(seq 125)).txt"
    mkdir "$d/muitos"; for i in $(seq 3000); do echo $i > "$d/muitos/arquivo com nome comprido número $i.txt"; done
    p=$d; for i in $(seq 40); do p="$p/nível $i"; done; mkdir -p "$p"; echo fundo > "$p/fim.txt"
    # O que se comprime, com zeros no meio, com buracos e com um fim que nunca foi escrito.
    texto 3000000 a > "$d/texto.log"; { texto 100000 b; head -c 400000 /dev/zero; letras 70000; texto 50001 c; } > "$d/misto.dat"
    truncate -s 40M "$h/Imagens/buraco.raw"; letras 100000 | dd of="$h/Imagens/buraco.raw" bs=100000 seek=100 conv=notrunc status=none
    letras 200000 > "$h/Imagens/foto.jpg"; touch -d '2019-03-04 05:06:07.5 UTC' "$h/Imagens/foto.jpg"
    texto 9000 m > "$h/Músicas/a.mp3"; letras 30000 > "$h/Downloads/x.iso"; echo '#!/bin/sh' > "$h/Downloads/programa.sh"; chmod 755 "$h/Downloads/programa.sh"
    echo codigo > "$h/Projetos/site/index.html"; echo solto > "$h/solto.txt"; chmod 600 "$h/Projetos/site/index.html"
    # Nada disto pode vir: atalhos, chaves, configurações, programas e o que está fora da pasta pessoal.
    echo '[Desktop Entry]' > "$h/Área de trabalho/jogo.desktop"; echo mesa > "$h/Área de trabalho/mesa.txt"
    ln -s /etc/passwd "$d/atalho para fora"; ln -s ../Imagens "$d/atalho de pasta"; ln -s "$d" "$h/volta"; mkfifo "$d/cano"
    echo 'segredo chave' > "$h/.ssh/id_ed25519"; mkdir "$d/.gnupg"; echo 'segredo gpg' > "$d/.gnupg/x"; echo 'segredo início' > "$h/.config/autostart/x.desktop"; echo 'segredo bin' > "$h/.local/bin/x"
    echo '# bash' > "$h/.bashrc"
    printf '{"roots":{"bookmark_bar":{"children":[{"name":"chrome","type":"url","url":"https://chrome.example/%s"}]},"other":{"children":[]},"synced":{"children":[]}}}' "$2" > "$h/.config/google-chrome/Default/Bookmarks"
    echo 'segredo senha' > "$h/.config/google-chrome/Default/Login Data"
    sqlite3 "$h/.mozilla/firefox/x.default/places.sqlite" "CREATE TABLE moz_places(id INTEGER PRIMARY KEY,url TEXT); CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY,type INT,fk INT,parent INT,position INT,title TEXT,guid TEXT);
        INSERT INTO moz_places VALUES(1,'https://raposa.example/'),(2,'https://visitado.example/');
        INSERT INTO moz_bookmarks VALUES(1,2,NULL,0,0,'','root________'),(2,2,NULL,1,0,'menu','menu________'),(3,2,NULL,1,1,'toolbar','toolbar_____'),(4,1,1,3,0,'Raposa','abcdefghijkl');"
    chown -R "$3:$3" "$h"; chmod 700 "$h"
    (cd "$h" && find Documentos Imagens Músicas Downloads "Área de trabalho" Projetos solto.txt -type f ! -name '*.desktop' ! -path '*/.gnupg/*' -exec sha256sum {} +) > "$1/../$2.somas"
}
"$@"
