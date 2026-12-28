#!/bin/sh
# Monta um repositório apt assinado com os .deb dados, para ir junto de uma release do GitHub.
#
#   publicar/repositorio.sh <origem> <pasta> <pacote.deb>...
#
# <origem> é o nome que o atualizador da Wind reconhece: Wind ou WindOS. A pasta recebe os .deb, o Packages.gz,
# o InRelease assinado e nada mais. Fica tudo no mesmo nível porque uma release não tem subpastas.
# A assinatura usa a única chave secreta do gpg de quem chama; GNUPGHOME diz onde ela está.
set -e
origem="$1"; pasta="$2"
[ $# -ge 3 ] || { sed -n '2,8p' "$0" >&2; exit 2; }
shift 2
case "$origem" in Wind | WindOS) ;; *) echo "Origem desconhecida: $origem" >&2; exit 2 ;; esac
mkdir -p "$pasta"
[ -z "$(ls -A "$pasta")" ] || { echo "A pasta $pasta não está vazia." >&2; exit 2; }
for d in "$@"; do
    # O GitHub troca alguns sinais nos nomes dos arquivos: aqui só entra o que ele deixa como está.
    nome=$(basename "$d" | tr -c 'A-Za-z0-9._\n-' '.')
    cp "$d" "$pasta/$nome"
done
cd "$pasta"
dpkg-scanpackages --multiversion . 2>/dev/null | sed 's|^Filename: \./|Filename: |' > Packages
[ "$(grep -c '^Package: ' Packages)" = $# ] || { echo "Algum pacote ficou de fora da lista." >&2; exit 1; }
arquiteturas=$(sed -n 's/^Architecture: //p' Packages | grep -v '^all$' | sort -u | tr '\n' ' ')
# Só com pacotes "all", o apt ainda precisa ver a arquitetura do computador aqui.
arquiteturas=${arquiteturas:-amd64 }
{
    echo "Origin: $origem"
    echo "Label: $origem"
    echo "Suite: stable"
    echo "Architectures: ${arquiteturas% }"
    echo "Date: $(LC_ALL=C date -Ru)"
    echo "SHA256:"
    gzip -9nk Packages
    for f in Packages Packages.gz; do
        echo " $(sha256sum $f | cut -d' ' -f1) $(stat -c %s $f) $f"
    done
} > Release
gpg --batch --yes ${WIND_SENHA_DA_CHAVE:+--pinentry-mode loopback --passphrase-fd 3} --digest-algo SHA512 --clearsign -o InRelease Release 3<<F
$WIND_SENHA_DA_CHAVE
F
# O apt fica com o comprimido, e o InRelease já traz o Release dentro.
rm Packages Release
