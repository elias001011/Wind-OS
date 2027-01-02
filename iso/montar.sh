#!/bin/bash
# Monta a ISO do Wind OS em modo live. Precisa de mmdebstrap, squashfs-tools, xorriso, mtools, dosfstools, attr e rsync, em
# qualquer Debian ou Ubuntu, e dos pacotes em dist/ (os do Wind OS e o da Wind).
#
#   sudo iso/montar.sh [pasta de trabalho]        a ISO sai em dist/
#
# São três camadas, uma por cima da outra:
#   sistema   Debian e windos-sistema, sem ambiente gráfico
#   wind      a Wind e os aplicativos básicos
#   vivo      só o que o pendrive usa: a conta de teste e as peças de ligar sem instalar
# O instalador copia "sistema" e "wind", ou só "sistema" quando a pessoa escolhe outro ambiente.
#
# Opções por variável: COMPRESSAO (padrão "zstd -Xcompression-level 19"), BASICOS_SEM="nome nome" para deixar aplicativos
# de fora, EXTRA_KERNEL, SUFIXO="~teste" para o nome dizer que é de teste, CACHE_APT=<pasta> para não baixar de novo, REDE_APT=<arquivo de opções do apt> e REDE_CA=<certificado>
# para montar atrás de um proxy. Nada das três últimas fica na ISO.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(id -u)" = 0 ] || { echo "Rode com sudo." >&2; exit 1; }
dist=$PWD/dist iso=$PWD/iso
t="${1:-/var/tmp/windos-iso}"
versao=$(cat VERSAO)${SUFIXO:+-${SUFIXO#\~}} data=$(date -u +%Y.%m.%d)
: "${COMPRESSAO:=zstd -Xcompression-level 19}" "${SUFIXO:=}" "${BASICOS_SEM:=}" "${EXTRA_KERNEL:=}"
passo() { printf '\n== %s (%s s)\n' "$*" "$SECONDS"; }

# Só limpa uma pasta que este script criou. Um caminho digitado por engano nunca apaga outro projeto.
. "$iso/pasta.sh"
t=$(validar_pasta_iso "$t")
marca="$t/.windos-iso-workdir"
mkdir -p -- "$t"
soltar() { awk -v t="$t/" 'index($2, t) == 1 {print $2}' /proc/mounts | sort -r | xargs -r -n1 umount -l; }
trap soltar EXIT
if [ -f "$marca" ]; then
    soltar
    rm -rf --one-file-system "$t"
    mkdir -p -- "$t"
fi
printf '%s\n' "Wind OS ISO workdir" > "$marca"
mkdir -p "$t"/{wind,vivo}/{cima,obra,junto} "$t/iso"/{live,boot/grub,.disk,EFI/BOOT}

# Liga e desliga uma raiz: o que os scripts dos pacotes esperam encontrar, e a internet de quem monta.
abrir() {
    mount -t proc proc "$1/proc"; mount -t sysfs sys "$1/sys"; mount -t devtmpfs dev "$1/dev"; mount -t devpts devpts "$1/dev/pts"
    mount -t tmpfs tmpfs "$1/run"; mount -t tmpfs tmpfs "$1/tmp"
    printf '#!/bin/sh\nexit 101\n' > "$1/usr/sbin/policy-rc.d"; chmod +x "$1/usr/sbin/policy-rc.d"
    cat /etc/resolv.conf > "$1/etc/resolv.conf"
    [ -z "${REDE_APT:-}" ] || cp "$REDE_APT" "$1/etc/apt/apt.conf.d/99rede"
    [ -z "${REDE_CA:-}" ] || cp "$REDE_CA" "$1/tmp/ca.crt"
    [ -z "${CACHE_APT:-}" ] || { mkdir -p "$CACHE_APT/partial"; mount --bind "$CACHE_APT" "$1/var/cache/apt/archives"; }
    mkdir "$1/tmp/dist"; mount --bind "$dist" "$1/tmp/dist"
}
fechar() {
    # O flatpak deixa um "gpg-agent" aberto lá dentro, que seguraria as pastas.
    for p in /proc/[0-9]*; do case "$(readlink "$p/root")" in "$1" | "$1"/*) kill "${p#/proc/}" 2>/dev/null || true ;; esac; done
    sleep 1
    awk -v t="$1/" 'index($2, t) == 1 {print $2}' /proc/mounts | sort -r | xargs -r -n1 umount
    rm -f "$1/usr/sbin/policy-rc.d" "$1/etc/apt/apt.conf.d/99rede" "$1/etc/resolv.conf"
    rm -rf "$1"/var/lib/apt/lists/* "$1"/var/cache/apt/*.bin "$1"/var/cache/apt/archives/*.deb "$1"/var/log/{apt,dpkg.log,alternatives.log,bootstrap.log} \
        "$1"/var/cache/debconf/*-old "$1"/var/lib/dpkg/*-old "$1"/root/.cache "$1"/var/lib/systemd/random-seed
    # Cada computador cria o próprio número no primeiro início. O do D-Bus serviria de cópia, e todos sairiam iguais.
    : > "$1/etc/machine-id"
    rm -f "$1/var/lib/dbus/machine-id"
}
dentro() { r="$1"; shift; chroot "$r" env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/root LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive ${REDE_CA:+https_proxy="${https_proxy:-}" SSL_CERT_FILE=/tmp/ca.crt} "$@"; }
# As fontes de atualização da Wind e do Wind OS vão no sistema, mas montar a ISO não depende de já haver uma release:
# aqui dentro, e só enquanto monta, elas aparecem desligadas.
calar() {
    for f in wind windos; do
        a="$1/etc/apt/sources.list.d/$f.sources"
        grep -qs '^Enabled: yes' "$a" || continue
        sed 's/^Enabled: yes/Enabled: no/' "$a" > "$1/tmp/$f.sources"
        mount --bind "$1/tmp/$f.sources" "$a"
    done
}
instalar() { r="$1"; shift; dentro "$r" apt-get -q -y -o Dpkg::Use-Pty=0 --no-install-recommends install "$@"; }

passo "Camada sistema"
cat > "$t/debian.sources" <<'F'
Types: deb
URIs: https://deb.debian.org/debian
Suites: testing
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: https://deb.debian.org/debian-security
Suites: testing-security
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
F
mmdebstrap --quiet --variant=minbase --format=directory --include=ca-certificates,apt-utils,debian-archive-keyring \
    ${REDE_APT:+--aptopt="$REDE_APT"} testing "$t/sistema" "$t/debian.sources"
S="$t/sistema"
rm -f "$S"/etc/apt/apt.conf.d/99mmdebstrap "$S"/etc/apt/sources.list "$S"/etc/apt/sources.list.d/*
cp "$t/debian.sources" "$S/etc/apt/sources.list.d/debian.sources"
# Português e inglês prontos; o instalador gera o idioma que a pessoa escolher.
printf 'locales locales/locales_to_be_generated multiselect pt_BR.UTF-8 UTF-8, en_US.UTF-8 UTF-8\nlocales locales/default_environment_locale select pt_BR.UTF-8\nkeyboard-configuration keyboard-configuration/xkb-keymap select br\n' > "$S/selecoes"
abrir "$S"
dentro "$S" debconf-set-selections /selecoes; rm "$S/selecoes"
dentro "$S" apt-get -q update
dentro "$S" sh -c 'apt-get -q -y -o Dpkg::Use-Pty=0 --no-install-recommends install /tmp/dist/windos-base_*.deb /tmp/dist/windos-ajustes_*.deb /tmp/dist/windos-aplicativos_*.deb /tmp/dist/windos-copia_*.deb /tmp/dist/windos-sistema_*.deb'
calar "$S"
echo windos > "$S/etc/hostname"
printf '127.0.0.1\tlocalhost\n127.0.1.1\twindos\n::1\tlocalhost ip6-localhost ip6-loopback\n' > "$S/etc/hosts"
# O instalador faz o initrd certo para cada computador; este aqui só ocuparia espaço.
rm -f "$S"/boot/initrd.img-*
fechar "$S"

passo "Camada wind"
W="$t/wind/junto"
mount -t overlay overlay -o "lowerdir=$S,upperdir=$t/wind/cima,workdir=$t/wind/obra" "$W"
abrir "$W"
calar "$W"
# Sem isso, cada pacote que mexe no initrd refaria um, só para ser jogado fora.
printf 'update_initramfs=no\n' > "$W/etc/initramfs-tools/update-initramfs.conf.vivo"
mv "$W/etc/initramfs-tools/update-initramfs.conf" "$W/tmp/uic"; mv "$W/etc/initramfs-tools/update-initramfs.conf.vivo" "$W/etc/initramfs-tools/update-initramfs.conf"
dentro "$W" apt-get -q update
dentro "$W" sh -c 'apt-get -q -y -o Dpkg::Use-Pty=0 --no-install-recommends install /tmp/dist/windos-wind_*.deb /tmp/dist/windos-ambiente_*.deb /tmp/dist/wind-wallpapers-wilma_*.deb /tmp/dist/windos-windows_*.deb /tmp/dist/windos-boas-vindas_*.deb /tmp/dist/wind_*_amd64.deb'
calar "$W"
sem=(); for a in $BASICOS_SEM; do sem+=(--sem "$a"); done
dentro "$W" windos-aplicativos instalar --basicos "${sem[@]}"
# De onde vem cada um, para o instalador mostrar também sem internet.
# Com os de 32 bits à vista só durante a conferência: a Steam pede, e o sistema só os liga para quem escolher um jogo.
dentro "$W" dpkg --add-architecture i386
dentro "$W" apt-get -q update
dentro "$W" windos-aplicativos conferir
dentro "$W" dpkg --remove-architecture i386
dentro "$W" apt-get -q update
mv "$W/tmp/uic" "$W/etc/initramfs-tools/update-initramfs.conf"

# Os programas que se escolhem no instalador sem internet. Ficam no pendrive como pacotes, fora do sistema que liga:
# quem só testa não carrega nenhum deles.
passo "Pacotes a mais"
mkdir -p "$t/iso/pacotes"
dentro "$W" windos-aplicativos pacotes > "$t/extras"
mapfile -t extras < "$t/extras"
mkdir -p "$W/tmp/vazia/partial"
# Os que vêm da página do próprio projeto, já conferidos com a soma que ela publica.
mkdir "$W/tmp/soltos"
dentro "$W" windos-aplicativos baixar /tmp/soltos > "$t/soltos"
mapfile -t soltos < "$t/soltos"
dentro "$W" apt-get -q -y -o Dir::Cache::archives=/tmp/vazia --no-install-recommends --print-uris install "${extras[@]}" "${soltos[@]}" | awk "/^'http/ {print \$2}" > "$t/lista"
dentro "$W" apt-get -q -y --no-install-recommends --download-only install "${extras[@]}" "${soltos[@]}"
(cd "$W/var/cache/apt/archives" && xargs -a "$t/lista" cp -t "$t/iso/pacotes")
for d in "${soltos[@]}"; do cp "$W$d" "$t/iso/pacotes/"; extras+=("$(dpkg-deb -f "$W$d" Package)"); done
mkdir "$W/tmp/pacotes"; mount --bind "$t/iso/pacotes" "$W/tmp/pacotes"
dentro "$W" sh -c 'cd /tmp/pacotes && apt-ftparchive packages . > Packages && apt-ftparchive release . > /tmp/Release && mv /tmp/Release .'
# Cada um tem de entrar sozinho só com o que está aqui.
dentro "$W" sh -c 'mkdir -p /tmp/listas/partial; echo "deb [trusted=yes] file:/tmp/pacotes ./" > /tmp/pendrive.list
    so="-o Dir::Etc::sourcelist=/tmp/pendrive.list -o Dir::Etc::sourceparts=- -o Dir::State::lists=/tmp/listas"
    apt-get -q $so update
    for p in "$@"; do apt-get -q -s $so --no-install-recommends install "$p" > /tmp/saida 2>&1 || { cat /tmp/saida; echo "Falta algo no pendrive para instalar $p" >&2; exit 1; }; done' - "${extras[@]}"
fechar "$W"

passo "Camada vivo"
V="$t/vivo/junto"
mount -t overlay overlay -o "lowerdir=$t/wind/cima:$S,upperdir=$t/vivo/cima,workdir=$t/vivo/obra" "$V"
abrir "$V"
calar "$V"
dentro "$V" apt-get -q update
instalar "$V" live-boot live-boot-initramfs-tools
dentro "$V" sh -c 'apt-get -q -y -o Dpkg::Use-Pty=0 --no-install-recommends install /tmp/dist/windos-janela_*.deb /tmp/dist/windos-instalador_*.deb gparted'
# O terminal da Recuperação não precisa ficar esperando.
dentro "$V" systemctl --global disable --quiet foot-server.service foot-server.socket
# A frase da cópia dos arquivos, do Calamares, sai mal traduzida.
u=$(find "$V/usr/lib" -path '*calamares/modules/unpackfs/main.py' | head -n 1)
sed -i 's/_("Filling up filesystems.")/("Copying the system" if libcalamares.globalstorage.value("windos_idioma") == "en" else "Copiando o sistema")/' "$u"
grep -q 'Copiando o sistema' "$u" || echo "Aviso: a frase da cópia mudou no Calamares" >&2
# Os dois não cabem no mesmo sistema: vão guardados, e o instalador põe o que serve ao computador.
mkdir -p "$V/usr/share/windos/instalador/pacotes"
dentro "$V" sh -c 'cd /tmp && apt-get -q download grub-efi-amd64 grub-pc && mv grub-*.deb /usr/share/windos/instalador/pacotes/'
cp "$dist"/windos-partida_*.deb "$dist"/windos-kde_*.deb "$dist"/windos-cinnamon_*.deb "$dist"/windos-xfce_*.deb "$dist"/windos-gnome_*.deb "$V/usr/share/windos/instalador/pacotes/"
# Quanto cada ambiente baixa, para o instalador dizer antes.
for a in kde cinnamon xfce gnome; do
    b=$(dentro "$V" sh -c "mkdir -p /tmp/vazia/partial; apt-get -o Dir::Cache::archives=/tmp/vazia --print-uris -q -y --no-install-recommends install /usr/share/windos/instalador/pacotes/windos-${a}_*.deb" | awk "/^'http/ {s += \$(NF-1)} END {print s + 0}")
    [ "$b" -gt 0 ] || { echo "O ambiente $a não instala" >&2; exit 1; }
    printf '"%s": %s\n' $a "$b"
done | paste -sd, | sed 's/^/{/; s/$/}/' > "$V/usr/share/windos/instalador/ambientes.json"
# Eles entram no disco sem internet, então tudo de que dependem tem de estar na primeira camada.
for deb in "$V"/usr/share/windos/instalador/pacotes/{grub,windos-partida}*.deb; do
    dpkg-deb -f "$deb" Depends | tr ',' '\n' | grep -v 'grub-efi-amd64 | grub-pc' | sed 's/|.*//; s/(.*//; s/ //g' | while read -r p; do
        [ "$(dpkg-query --admindir="$S/var/lib/dpkg" -W -f '${db:Status-Abbrev}' "$p" 2>/dev/null)" = "ii " ] || { echo "Falta $p para ${deb##*/}" >&2; exit 1; }
    done
done
rsync -rl --chmod=D755,Fu=rwX,Fgo=rX "$iso/vivo/" "$V/"
# O nome próprio dá o ícone certo na barra. Nasce aqui porque muitos programas não extraem um atalho para fora da pasta.
ln -sf /usr/lib/qt6/bin/qml "$V/usr/share/windos/vivo/windos-boas-vindas"
chmod 440 "$V/etc/sudoers.d/vivo"
dentro "$V" useradd --create-home --shell /bin/bash --comment "Wind OS" --groups sudo,audio,video,netdev,plugdev,input windos
dentro "$V" passwd --quiet --delete windos
# No pendrive a tela não apaga sozinha: apagaria no meio da instalação.
# O atalho de instalar fica na barra e na área de trabalho (este vem do "idioma"), e a janela "Testar ou instalar" abre junto.
install -d "$V/home/windos/.config/wind" "$V/home/windos/.config/autostart"
printf '[tela]\napagar_minutos=0\napagar_minutos_bateria=0\n\n[area_de_trabalho]\nicones=true\n\n[dock]\nfixados=windos-instalador.desktop;brave-origin.desktop;nemo.desktop;org.gnome.Ptyxis.desktop;\n' > "$V/home/windos/.config/wind/wind.conf"
printf '[Desktop Entry]\nType=Application\nName=Wind OS\nExec=/usr/share/windos/vivo/boas-vindas\n' > "$V/home/windos/.config/autostart/windos-boas-vindas.desktop"
# A conta do pendrive não tem senha, e sem ela o chaveiro pediria uma ao abrir o navegador. Este fica aberto, só na memória.
install -d -m 700 "$V/home/windos/.local" "$V/home/windos/.local/share" "$V/home/windos/.local/share/keyrings"
printf '[keyring]\ndisplay-name=Pendrive\nctime=0\nmtime=0\nlock-on-idle=false\nlock-after=false\n' > "$V/home/windos/.local/share/keyrings/Pendrive.keyring"
printf 'Pendrive' > "$V/home/windos/.local/share/keyrings/default"
chmod 600 "$V"/home/windos/.local/share/keyrings/*
dentro "$V" chown -R windos:windos /home/windos/.config /home/windos/.local
ln -sf /usr/share/zoneinfo/America/Sao_Paulo "$V/etc/localtime"
dentro "$V" update-initramfs -c -k all
cp "$V"/boot/vmlinuz-* "$t/iso/live/vmlinuz"
cp "$V"/boot/initrd.img-* "$t/iso/live/initrd"
rm "$V"/boot/initrd.img-*

passo "Partida"
# Secure Boot: o shim da Microsoft e o GRUB assinado do Debian para mídias, que procura /boot/grub ao lado de /.disk/info.
cp "$V/usr/lib/shim/shimx64.efi.signed" "$t/iso/EFI/BOOT/BOOTX64.EFI"
cp "$V/usr/lib/shim/mmx64.efi" "$t/iso/EFI/BOOT/mmx64.efi" 2>/dev/null || cp "$V/usr/lib/shim/mmx64.efi.signed" "$t/iso/EFI/BOOT/mmx64.efi"
cp "$V/usr/lib/grub/x86_64-efi-signed/gcdx64.efi.signed" "$t/iso/EFI/BOOT/grubx64.efi"
sed "s|@EXTRA@|$EXTRA_KERNEL|" "$iso/grub.cfg" > "$t/iso/boot/grub/grub.cfg"
echo "Wind OS $versao ($data)" > "$t/iso/.disk/info"
mkdir -p "$t/iso/boot/grub/fonts" "$t/iso/boot/grub/i386-pc"
cp "$V/usr/share/grub/unicode.pf2" "$t/iso/boot/grub/fonts/"
cp -r "$V/usr/share/grub/themes/windos" "$t/iso/boot/grub/tema"
cp "$V"/usr/lib/grub/i386-pc/*.{mod,lst} "$t/iso/boot/grub/i386-pc/"
dentro "$V" grub-mkimage -O i386-pc-eltorito -p /boot/grub -o /tmp/eltorito.img biosdisk iso9660 part_msdos part_gpt normal search linux all_video gfxterm font
cp "$V/tmp/eltorito.img" "$t/iso/boot/grub/i386-pc/eltorito.img"
cp "$V/usr/lib/grub/i386-pc/boot_hybrid.img" "$t/boot_hybrid.img"
truncate -s 8M "$t/efi.img"
mkfs.vfat -n WINDOS_EFI "$t/efi.img" >/dev/null
mcopy -s -i "$t/efi.img" "$t/iso/EFI" ::
fechar "$V"

passo "Comprimir"
comprimir() { # <pasta> <nome>
    # shellcheck disable=SC2086
    mksquashfs "$1" "$t/iso/live/$2.squashfs" -comp $COMPRESSAO -b 1M -noappend -quiet -no-progress -wildcards -e 'proc/*' 'sys/*' 'dev/*' 'run/*' 'tmp/*'
}
umount "$V" "$W"
# O instalador copia as duas primeiras camadas uma sobre a outra. Se a segunda apagasse algo da primeira, o disco ficaria
# diferente do pendrive.
apagado=$(find "$t/wind/cima" -type c
    { getfattr -R -h --absolute-names -n trusted.overlay.opaque "$t/wind/cima" 2>/dev/null || true; } | sed -n "s|^# file: $t/wind/cima/||p" |
        while read -r d; do [ ! -e "$S/$d" ] || echo "$d"; done || true)
[ -z "$apagado" ] || { printf 'A camada wind apaga arquivos da camada sistema:\n%s\n' "$apagado" >&2; exit 1; }
comprimir "$S" 1-sistema
comprimir "$t/wind/cima" 2-wind
comprimir "$t/vivo/cima" 3-vivo
printf '1-sistema.squashfs\n2-wind.squashfs\n3-vivo.squashfs\n' > "$t/iso/live/filesystem.module"
(cd "$t/iso" && find . -type f ! -name sha256sum.txt ! -path './boot/grub/i386-pc/eltorito.img' -print0 | sort -z | xargs -0 sha256sum > sha256sum.txt)

passo "ISO"
saida="$dist/wind-os-$versao-$data-amd64.iso"
xorriso -as mkisofs -quiet -iso-level 3 -r -J -joliet-long -V WINDOS -o "$saida.part" \
    --grub2-mbr "$t/boot_hybrid.img" -partition_offset 16 --mbr-force-bootable \
    -append_partition 2 0xef "$t/efi.img" -appended_part_as_gpt \
    -c boot/boot.cat -b boot/grub/i386-pc/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info \
    -eltorito-alt-boot -e '--interval:appended_partition_2:all::' -no-emul-boot "$t/iso"
mv -f -- "$saida.part" "$saida"
passo "Pronto"
du -h --apparent-size "$t"/iso/live/* "$saida"
