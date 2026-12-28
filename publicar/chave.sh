#!/bin/bash
# Cria a chave que assina os pacotes da Wind e do Wind OS. Rode uma vez só, no seu computador:
#
#   publicar/chave.sh
#
# A parte pública fica em publicar/wind.asc e vai para o repositório. A secreta fica em um arquivo na sua pasta
# pessoal e, se o programa "gh" estiver conectado, vai para os segredos do GitHub. Ela nunca aparece na tela.
set -euo pipefail
cd "$(dirname "$0")"
. ./projeto.sh
copia="$HOME/wind-chave-secreta.asc"
command -v gpg >/dev/null || { echo "Falta o gpg: sudo apt install gnupg"; exit 1; }
if [ -e wind.asc ] || [ -e "$copia" ]; then
    echo "Já existe uma chave (publicar/wind.asc ou $copia). Não troquei nada."
    echo "Trocar a chave faz quem já usa a Wind parar de receber atualizações."
    exit 1
fi
t=$(mktemp -d -p "${XDG_RUNTIME_DIR:-/tmp}")
export GNUPGHOME="$t"
trap 'gpgconf --kill all 2>/dev/null || true; rm -rf "$t"' EXIT
gpg --batch --quiet --passphrase '' --quick-generate-key "Wind (pacotes)" ed25519 sign never 2>/dev/null
(umask 077 && gpg --batch --armor --export-secret-keys > "$copia")
gpg --armor --export > wind.asc
echo "Chave criada."
falta=""
for p in $projetos; do
    if command -v gh >/dev/null && gh secret set WIND_CHAVE -R "$p" < "$copia" 2>/dev/null; then
        echo "1. O segredo WIND_CHAVE já está em $p."
    else
        falta="$falta $p"
    fi
done
for p in $falta; do
    echo "1. No GitHub, em $p: Settings, Secrets and variables, Actions, New repository secret."
    echo "   Nome: WIND_CHAVE. Valor: o conteúdo do arquivo $copia"
done
[ -z "$falta" ] || echo "   Para copiar sem mostrar na tela: wl-copy < $copia"
echo "2. Guarde uma cópia de $copia fora deste computador e depois apague o arquivo daqui."
echo "   Sem ela não dá para publicar atualizações que a Wind já instalada aceite."
echo "3. Envie a parte pública: git add publicar/wind.asc && git commit -m 'Chave pública dos pacotes' && git push"
echo "4. Copie publicar/wind.asc para a pasta publicar/ do outro projeto e envie lá também."
