# Publicar uma versão do Wind OS

As atualizações da Wind e do Wind OS chegam pelo mesmo caminho: cada release do GitHub leva os pacotes `.deb` e um repositório apt assinado, e a página Atualizações das Configurações as mostra em dois grupos, "Wind DE" e "Wind OS". São dois repositórios e uma chave só, a que o `publicar/chave.sh` da Wind cria.

O pacote `windos-base` instala o endereço (`windos.sources`) e a chave pública. Enquanto `publicar/wind.asc` não existir aqui, ele sai sem os dois, e o sistema não procura versões novas dele em lugar nenhum. Por isso **a chave pública tem de entrar antes da ISO**.

## Uma vez só

1. Deixe os dois repositórios públicos, com os nomes `Wind-DE` e `Wind-OS`. As atualizações são baixadas sem login.
2. No seu computador, na pasta da Wind, rode `publicar/chave.sh` e siga o que ele disser. Ele prepara os dois projetos. A chave secreta não deve passar por conversa, e-mail nem commit.
3. O arquivo `publicar/wind.asc` tem de estar igual nos dois.

## Cada versão

1. Aumente o número em `VERSAO` e envie para a `main`. O pacote das fotos tem o próprio número, em `pacotes/wind-wallpapers-wilma/VERSAO`: só aumente quando as fotos mudarem, para ninguém baixar 25 MB à toa.
2. Crie a tag com o mesmo número: `git tag v0.2.1 && git push origin v0.2.1`.

A ação "Publicar" compila no Debian Testing, roda os testes, assina e cria a release. Se algo falhar, nada fica público. Com "-" na versão, como `v0.3.0-beta.1`, sai um pré-lançamento, que não chega a quem só atualiza. Para só conferir se compila: Actions, Publicar, Run workflow.

Para testar em um computador antes de lançar: Actions, ISO, Run workflow, escolha o ramo e deixe `teste`. A ISO fica na página da execução, para quem entrou no GitHub, e os pacotes dela saem como `~teste`: depois do lançamento, quem a instalou recebe a versão final pela página Atualizações. Essa ISO usa a Wind do ramo de mesmo nome ou, sem ele, da `main`.

A ISO não precisa ser refeita: quem já instalou recebe tudo pela página Atualizações, e o instalador do pendrive se atualiza sozinho na tela da Internet, antes de mexer em qualquer disco.

## Detalhes

- A pasta é a mesma da Wind. Só mudam `projeto.sh`, `montar.sh` e `windos.sources`: o que mudar nos outros arquivos, mude nos dois projetos.
- Um pacote novo tem de entrar na lista de `projeto.sh`. O `montar.sh` para e avisa se faltar.
- O instalador novo pode abrir em uma ISO antiga: o que vai para o disco ainda é o sistema dela, e a chave e o endereço também. Se ele passar a precisar de algo que só a ISO nova tem, ponha no `Depends` de `pacotes/windos-instalador/control` com a versão, como `windos-aplicativos (>= 0.4.0)`. O que estiver neste repositório vem junto; se não der, o pendrive fica com o instalador que já tem e avisa.
- A release leva também a versão anterior de cada pacote, para quem leu a lista logo antes da troca. Antes de reutilizar qualquer pacote, a publicação confere o `InRelease`, o SHA256 do `Packages.gz` e os tamanhos e somas de todos os `.deb` com a chave do projeto. A montagem da ISO confere da mesma forma a release estável da Wind-DE. Se a release anterior estiver incompleta ou não tiver um índice assinado com a chave atual, a ação para sem publicar: restaure os arquivos originais conferidos antes de repetir.
