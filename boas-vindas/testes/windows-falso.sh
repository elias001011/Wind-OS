#!/bin/bash
# Faz um "Windows" de mentira em um arquivo, para testar a leitura. Precisa de root, ntfs-3g, setfattr, sqlite3 e hivexsh.
#
#   windows-falso.sh IMAGEM REGISTRO-BASE [TAMANHO]
#
# REGISTRO-BASE é um arquivo de registro qualquer (o testhive do nt-hive serve): dele sai um NTUSER.DAT.
set -e
img=$1; base=$2; tam=${3:-17500M}
m=$(mktemp -d)
trap 'umount "$m" 2>/dev/null; rmdir "$m"' EXIT
rm -f "$img"; truncate -s "$tam" "$img"
mkntfs -qFf -c "${CLUSTER:-4096}" -L Windows "$img" >/dev/null 2>&1
ntfs-3g -o compression,big_writes "$img" "$m"

letras() { head -c "$1" /dev/urandom; }
texto() { yes "linha de texto que se comprime bem, $2" | head -c "$1"; }
u="$m/Users/ana"; od="$u/OneDrive"
mkdir -p "$m/Windows/System32" "$m/Users/Public/Documents" "$m/Users/Default" "$m/Program Files" "$u"/{Desktop,Downloads,Music,Videos} "$od"/{Documentos,Imagens,"Cofre antigo"} "$m/Users/bruno/Documents"
printf 'HIBR' > "$m/hiberfil.sys"; texto 100000 x >> "$m/hiberfil.sys"
[ -z "$DESLIGADO" ] || head -c 4096 /dev/zero > "$m/hiberfil.sys"

# Tamanhos que caem em cada jeito de guardar: dentro do registro, um pedaço, muitos pedaços.
d="$od/Documentos"
: > "$d/vazio.txt"; echo oi > "$d/pequeno.txt"; letras 700 > "$d/quase.bin"; letras 4096 > "$d/um-bloco.bin"; letras 5000001 > "$d/relatório final (1).pdf"
echo a > "$d/ação, coração & emoji 🎮.txt"; echo b > "$d/$(printf 'ç%.0s' $(seq 200)).txt"
echo '[x]' > "$d/desktop.ini"; echo t > "$d/~\$aberto.docx"; echo l > "$d/atalho.lnk"
mkdir "$d/muitos"; for i in $(seq 3000); do echo $i > "$d/muitos/arquivo com nome comprido número $i.txt"; done
p="$d"; for i in $(seq 30); do p="$p/nível $i"; done; mkdir -p "$p"; echo fundo > "$p/fim.txt"
# Comprimido pelo NTFS.
mkdir "$d/comprimida"; setfattr -h -v 0x00000800 -n system.ntfs_attrib_be "$d/comprimida"
texto 3000000 a > "$d/comprimida/texto.log"; letras 300000 > "$d/comprimida/ruido.bin"
{ texto 100000 b; head -c 400000 /dev/zero; letras 70000; texto 50001 c; } > "$d/comprimida/misto.dat"
# Com buracos, e com um fim que nunca foi escrito.
truncate -s 40M "$od/Imagens/buraco.raw"; letras 100000 | dd of="$od/Imagens/buraco.raw" bs=1 seek=10000000 conv=notrunc status=none bs=100000 seek=100
# Fragmentado a ponto de o mapa dele ocupar vários registros.
f="$u/Videos/jogo.mkv"; g="$m/Program Files/enche"
exec 7>"$f" 8>"$g"; python3 -I - <<'P'
import os
for i in range(6000):
    os.write(7, bytes([i % 251]) * 4096); os.write(8, b"x" * 4096)
P
exec 7>&- 8>&-
rm "$g"
touch -d '2019-03-04 05:06:07.5' "$od/Imagens/foto.jpg"; letras 200000 > "$od/Imagens/foto.jpg"; touch -d '2019-03-04 05:06:07.5' "$od/Imagens/foto.jpg"
echo "conteudo extra" > "$d/com-fluxo.txt"; setfattr -h -n user.Zone.Identifier -v "[ZoneTransfer]" "$d/com-fluxo.txt"
letras 9000 > "$u/Music/música.mp3"; ln "$u/Music/música.mp3" "$u/Music/outro nome.mp3"
echo solto > "$od/Cofre antigo/solto.txt"; echo baixado > "$u/Downloads/setup.exe"; echo mesa > "$u/Desktop/nota.txt"
echo do-bruno > "$m/Users/bruno/Documents/bruno.txt"; echo pub > "$m/Users/Public/Documents/p.txt"

# OneDrive: um arquivo já baixado e dois que só existem na nuvem. A marca é a mesma, muda o atributo.
marca() { setfattr -h -n system.ntfs_reparse_data -v 0x1a600090080000000102030405060708 "$1"; }
letras 33333 > "$d/baixado.docx"
(cd "$u" && sha256sum OneDrive/Documentos/baixado.docx) > "$img.somas"
marca "$d/baixado.docx"
for n in 1 2; do truncate -s 5000000 "$d/nuvem $n.pptx"; setfattr -h -v 0x00001020 -n system.ntfs_attrib_be "$d/nuvem $n.pptx"; marca "$d/nuvem $n.pptx"; done
# Atalhos de pasta que o Windows cria para programas antigos.
mkdir "$u/Documents"; mkdir "$d/Minhas Imagens"
alvo=$(printf '\\??\\C:\\Users\\ana\\Pictures' | iconv -t UTF-16LE | od -An -v -tx1 | tr -d ' \n'); n=$((${#alvo} / 2))
le() { printf '%02x%02x' $(($1 & 255)) $(($1 >> 8)); }
setfattr -h -n system.ntfs_reparse_data -v "0x030000a0$(le $((n + 12)))0000$(le 0)$(le $n)$(le $((n + 2)))$(le 0)${alvo}00000000" "$d/Minhas Imagens"

# Registro da conta.
cp "$base" "$img.reg"; chmod u+w "$img.reg"
pasta='Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
{
    c=""; IFS='\'; for k in $pasta; do echo "cd \\$c"; echo "add $k"; c="$c$k\\"; done; unset IFS
    echo "cd \\$pasta"
    printf 'setval 4\nPersonal\nexpandstring:%s\nMy Pictures\nexpandstring:%s\nDesktop\nexpandstring:%s\nMy Video\nexpandstring:%s\n' \
        '%USERPROFILE%\OneDrive\Documentos' '%USERPROFILE%\OneDrive\Imagens' '%USERPROFILE%\Desktop' "${VIDEOS:-%USERPROFILE%\\Videos}"
    echo 'cd \'; echo 'add Environment'; echo 'cd \Environment'; printf 'setval 1\nOneDrive\nexpandstring:C:\\Users\\ana\\OneDrive\n'
    echo commit
} | hivexsh -w "$img.reg"
cp "$img.reg" "$u/NTUSER.DAT"; cp "$base" "$m/Users/bruno/NTUSER.DAT"

# Navegadores e papel de parede.
c="$u/AppData/Local/Google/Chrome/User Data"; mkdir -p "$c/Default" "$c/Profile 1" "$c/System Profile"
marcas() { printf '{"checksum":"0","roots":{"bookmark_bar":{"children":[{"id":"5","name":"%s","type":"url","url":"https://%s.example/"},{"id":"6","name":"Estudo","type":"folder","children":[{"id":"7","name":"Prova & cia","type":"url","url":"https://prova.example/?a=1&b=2"}]}],"id":"1","name":"Barra","type":"folder"},"other":{"children":[],"type":"folder"},"synced":{"children":[],"type":"folder"}},"version":1}' "$1" "$1"; }
marcas chrome > "$c/Default/Bookmarks"; marcas segundo > "$c/Profile 1/Bookmarks"; echo segredo > "$c/Default/Login Data"
e="$u/AppData/Local/Microsoft/Edge/User Data/Default"; mkdir -p "$e"; marcas edge > "$e/Bookmarks"
x="$u/AppData/Roaming/Mozilla/Firefox/Profiles/abc.default-release"; mkdir -p "$x"
python3 -I - "$x" <<'P'
import shutil, sqlite3, sys, tempfile, os
t = tempfile.mkdtemp(); f = t + "/places.sqlite"
db = sqlite3.connect(f); db.execute("pragma journal_mode=wal"); db.execute("pragma wal_autocheckpoint=0")
db.executescript("""create table moz_places(id integer primary key, url text, title text);
create table moz_bookmarks(id integer primary key, type int, fk int, parent int, position int, title text, guid text);
insert into moz_bookmarks values(1,2,null,0,0,'','root________'),(2,2,null,1,0,'menu','menu________'),(3,2,null,1,1,'toolbar','toolbar_____'),
(4,2,null,1,2,'tags','tags________'),(5,2,null,1,3,'unfiled','unfiled_____'),(6,2,null,1,4,'mobile','mobile______');
insert into moz_places values(1,'https://raposa.example/','Raposa'),(2,'https://visitado.example/','só histórico');
insert into moz_bookmarks values(7,1,1,3,0,'Raposa','aaaaaaaaaaaa');""")
db.execute("pragma wal_checkpoint(truncate)")
# Este só chegou ao arquivo ao lado.
db.execute("insert into moz_places values(3,'https://recente.example/','Recente')"); db.execute("insert into moz_bookmarks values(8,1,3,5,0,'Recente','bbbbbbbbbbbb')"); db.commit()
for n in os.listdir(t):
    if not n.endswith("shm"): shutil.copyfile(t + "/" + n, sys.argv[1] + "/" + n)
P
t="$u/AppData/Roaming/Microsoft/Windows/Themes"; mkdir -p "$t"; printf '\xff\xd8\xff\xe0' > "$t/TranscodedWallpaper"; letras 50000 >> "$t/TranscodedWallpaper"
sync; umount "$m"
# As somas de tudo, lidas do disco já fechado. O que tem a marca do OneDrive o ntfs-3g não abre.
ntfs-3g -o ro "$img" "$m"
(cd "$u" && find OneDrive Music Videos Desktop Downloads -type f -print0 | sort -z | xargs -0 sha256sum) >> "$img.somas"
umount "$m"
echo "$img"
