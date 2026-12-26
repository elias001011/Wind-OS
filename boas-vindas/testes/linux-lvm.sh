#!/bin/bash
# Faz um disco com LVM a partir de duas imagens prontas, a raiz e a das pastas pessoais, sem precisar do LVM do kernel.
#   linux-lvm.sh DISCO RAIZ PESSOAL
# O volume da raiz fica em dois pedaços, como depois de alguém aumentar. Precisa de root e do pacote lvm2.
set -e
disco=$1; raiz=$2; pessoal=$3; n=exemplo$$
l() { "$@" --driverloaded n --config 'devices { use_devicesfile=0 scan=["/dev"] filter=["a|^'"$d"'$|","r|.*|"] } activation { udev_sync=0 udev_rules=0 } log { verbose=0 } backup { backup=0 archive=0 }' >&2; }
mb() { echo $((($(stat -c %s "$1") + 4194303) / 4194304)); }
a=$(mb "$raiz"); b=$(mb "$pessoal")
truncate -s $(((a + b + 4) * 4))M "$disco"; d=$(losetup -f --show "$disco"); trap 'losetup -d "$d"' EXIT
l pvcreate -q "$d"; l vgcreate -q "$n" "$d"
l lvcreate -q -an -Zn -Wn -l 3 -n raiz "$n"; l lvcreate -q -an -Zn -Wn -l "$b" -n pessoal "$n"; l lvextend -q -l "$a" "$n/raiz"
comeco=$(($(l pvs --noheadings --units b --nosuffix -o pe_start "$d" 2>&1 | grep -o '[0-9]\+' | tail -1)))
poe() { dd if="$1" of="$d" bs=4M iflag=skip_bytes,count_bytes oflag=seek_bytes conv=notrunc,sparse status=none skip="$2" count="$3" seek=$((comeco + $4 * 4194304)); }
poe "$raiz" 0 12582912 0; poe "$raiz" 12582912 99999999999 $((3 + b)); poe "$pessoal" 0 99999999999 3
sync "$d"
