# Publicar uma versão do Wind OS

As atualizações da Wind e do Wind OS chegam pelo mesmo caminho: cada release do GitHub leva os pacotes `.deb` e um repositório apt assinado, e a página Atualizações das Configurações as mostra em dois grupos, "Wind DE" e "Wind OS". São dois repositórios e uma chave só, a que o `publicar/chave.sh` da Wind cria.

O pacote `windos-base` instala o endereço (`windos.sources`) e a chave pública. Enquanto `publicar/wind.asc` não existir aqui, ele sai sem os dois, e o sistema não procura versões novas dele em lugar nenhum. Por isso **a chave pública tem de entrar antes da ISO**.

## Uma vez só

1. Deixe os dois repositórios públicos, com os nomes `Wind-DE` e `Wind-OS`. As atualizações são baixadas sem login.
2. No seu computador, na pasta da Wind, rode `publicar/chave.sh` e siga o que ele disser. A chave secreta não deve passar por conversa, e-mail nem commit.
3. O segredo `WIND_CHAVE` e o arquivo `publicar/wind.asc` têm de estar nos dois repositórios, iguais.

## Cada versão

1. Aumente o número em `VERSAO` e envie para a `main`. O pacote das fotos tem o próprio número, em `pacotes/wind-wallpapers-wilma/VERSAO`: só aumente quando as fotos mudarem, para ninguém baixar 25 MB à toa.
2. No GitHub, em Actions, Publicar, aperte "Run workflow" e marque "Publicar a versão".

A ação compila no Debian Testing, roda os testes, assina e cria a tag e a release. Se algo falhar, nada fica público. Sem marcar a caixa, ela só compila e confere. Com "-" na versão, como `0.3.0-beta.1`, sai um pré-lançamento, que não chega a quem só atualiza.

A ISO não precisa ser refeita: quem já instalou recebe tudo pela página Atualizações. O `windos-instalador` e o `windos-janela` ficam fora da release, porque só existem no pendrive.

## Detalhes

- A primeira release tem de ter um número maior que o da ISO. Dois arquivos diferentes com o mesmo número confundem o apt, e por isso um pacote que não mudou de versão vai com o arquivo que já estava publicado.
- A release leva também a versão anterior de cada pacote, para quem leu a lista logo antes da troca.
- `repositorio.sh` é o mesmo da Wind. Se mudar lá, mude aqui.
