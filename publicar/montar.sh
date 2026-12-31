#!/bin/sh
# Compila, testa e empacota o Wind OS dentro de um contêiner limpo do Debian Testing. Chamado pela ação do GitHub.
# Aqui não entra a chave de assinatura nem senha nenhuma.
#
#   publicar/montar.sh <tag>      a tag é "v" e a versão do arquivo VERSAO: v0.2.0, ou v0.3.0-beta.1 para testes.
#                                 Com "teste" no lugar dela, só compila e confere.
set -e
cd "$(dirname "$0")/.."
versao=$(cat VERSAO)
[ "$1" = teste ] || [ "$1" = "v$versao" ] || { echo "A tag é $1, mas o arquivo VERSAO diz $versao." >&2; exit 1; }
export DEBIAN_FRONTEND=noninteractive
apt-get -q update
apt-get -q -y install --no-install-recommends build-essential ca-certificates cargo dpkg-dev pkg-config python3 xz-utils \
    libgtk-4-dev libgtk4-layer-shell-dev libsqlite3-dev qt6-base-dev python3-yaml
python3 -B -m unittest discover -s testes -p 'test_*.py'
for p in boas-vindas aplicativos-windows; do (cd "$p" && cargo test --locked); done
./empacotar.sh
(cd aplicativos-windows && ./empacotar.sh)
# A lista de publicar/projeto.sh é escrita à mão: um pacote novo que faltar nela nunca chegaria a ninguém.
. publicar/projeto.sh
for d in dist/*.deb; do
    n=${d##*/}; n=${n%%_*}
    [ "$n" != wind ] || continue
    case " $pacotes " in *" ${n}_*.deb "*) ;; *) echo "Falta $n em publicar/projeto.sh." >&2; exit 1 ;; esac
done
