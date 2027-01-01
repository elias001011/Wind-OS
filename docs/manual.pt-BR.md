# Manual do Wind OS

[English](manual.md) · **Português**

Os detalhes que a página principal deixa de fora. A apresentação está no [README](../README.pt-BR.md), o ambiente tem [o manual dele](https://github.com/elias001011/Wind-DE/blob/main/docs/manual.pt-BR.md), e como compilar está em [desenvolvimento](development.pt-BR.md).

## Aplicativos e de onde vêm

`windos-aplicativos listar` mostra um selo para cada um: **Debian**, **Flathub** ou **Site oficial** (o repositório do próprio fabricante, ou a página de versões do projeto). O selo, a versão e o tamanho não são escritos à mão: `windos-aplicativos conferir` lê o que cada repositório assina, e falha se um pacote aparecer vindo de outro lugar. O que é escolha nossa fica em `pacotes/windos-aplicativos/raiz/usr/share/windos/catalogo/aplicativos.toml`.

Quem vem da página do próprio projeto, como o Zenify e o LinuxToys, entra pelo `.deb` da última versão estável, conferido com a soma que a página publica. Esses se atualizam por conta própria e não passam pela página Atualizações.

Os aplicativos são instalados um a um, e não por um pacote que os amarra. Dá para desinstalar qualquer um sem levar o resto.

No Nemo, o botão direito de uma pasta tem **Abrir projeto no VS Code** e **Abrir projeto no terminal**. Eles usam apenas os programas instalados e guardam as últimas pastas abertas na lista Projetos recentes da Wind. Nada é procurado ou baixado automaticamente.

## Nada em segundo plano

De fábrica, nada procura, baixa ou instala sozinho: os relógios do apt, do `fwupd`, do `man-db` e do `e2scrub` vêm parados, e a loja vem com as atualizações automáticas desligadas. `unattended-upgrades` e `snapd` não vêm. Continuam só a limpeza semanal do SSD (`fstrim`), a cópia diária da lista de pacotes e o acerto da hora.

## Particionar à mão

No instalador, **Particionar à mão** mostra o disco como ele está e como vai ficar. Cada partição abre e mostra o que dá para fazer com ela: manter, diminuir, apagar, usar como pasta pessoal (sem formatar, com os arquivos) ou como swap. Em um espaço livre você cria a do Wind OS, a da pasta pessoal e a de swap, com o tamanho em uma barra e Btrfs ou ext4. Em ext4 não há cópias do sistema. Nada é escrito antes do resumo, e o plano inteiro é conferido de novo antes da primeira mudança. A partição de partida que já existe é aproveitada; sem uma que sirva, o Wind OS separa 512 MB do lugar dele.

LVM, RAID, outros formatos e computadores sem UEFI continuam no particionador completo, na mesma tela.

## Ajustes

`windos-ajustes` mostra cada ajuste e como está. `sudo windos-ajustes desligar zram` e `ligar` mudam um por vez, o que serve também para medir se ele ajuda. `paginas` e `split-lock` vêm desligados porque o efeito muda de jogo para jogo.

Na Steam, em Opções de inicialização, `game-performance %command%` põe o computador em modo desempenho só enquanto o jogo estiver aberto.

O que ficou de fora de propósito: `ananicy-cpp` e `sched-ext` (rodam o tempo todo), kernel próprio (perde a assinatura do Debian, que o Secure Boot pede) e pacotes recompilados.

O swap é só a memória comprimida (zram). Quem quiser também um arquivo no disco marca "Reservar swap no disco" no instalador, ou liga depois nas configurações da Wind. Ele fica no subvolume `@swap`, fora das cópias do sistema, e só entra em uso quando a memória comprimida enche.

## Quando algo dá errado

- **Cópias:** antes de instalar, atualizar ou remover pacotes, o sistema guarda uma cópia de si mesmo (Btrfs, sem duplicar os dados). Elas aparecem no menu de ligar e saem sozinhas depois de um tempo. A pasta pessoal não entra nelas.
- **Kernel anterior:** fica guardado, e o computador volta ao menu se o novo não ligar.
- **Espaço guardado:** 1 GB fica reservado. Com o disco cheio, ele é solto ao ligar e o sistema abre.
- **Recuperação:** no menu de ligar e no pendrive. Volta a uma cópia, troca o kernel, libera espaço, conserta os pacotes, abre um terminal ou reinstala só o sistema, mantendo arquivos, contas e aplicativos.

### O que protege a Recuperação

- Ela pede a senha de um administrador do sistema instalado antes de ler ou mudar qualquer coisa, e espera cada vez mais depois de senhas erradas.
- A tela roda em uma conta sem poder nenhum, sem outros terminais. As ações são uma lista fixa, com os dados conferidos, e o ajudante só atende depois da senha.
- Editar o menu de ligar pede uma senha que ninguém tem: ela é sorteada na instalação e não fica guardada. Sem isso, dava para virar administrador acrescentando uma palavra.
- Os kernels vêm só do repositório assinado do Debian, e o Secure Boot continua valendo.

Sem criptografia, quem tem o computador na mão pode ligar por outro pendrive ou tirar o disco e ler os arquivos. Isso nenhuma senha de tela evita, em sistema nenhum.

## Transformar um Debian Testing em Wind OS

Ponha em `dist/` o pacote da Wind (`wind_*_amd64.deb`) e rode:

```sh
./empacotar.sh
sudo ./instalar.sh
```

`--sem calculadora` deixa um aplicativo de fora, `--com steam` ou `--com steam:flathub` soma um, `--jogos` instala o `windos-jogos`, e `--sem-aplicativos` instala só o sistema e a Wind.

O brilho da tela e a luz do teclado usam o serviço `systemd-backlight@` do Debian, por aparelho, que recupera os valores na partida e os guarda no desligamento normal. O Wind OS não o desliga. Monitores externos DDC guardam seu brilho no próprio firmware, quando suportado. O Bluetooth começa desligado em uma instalação nova do Wind OS; o ambiente Wind lembra mudanças anteriores de cada adaptador sem um serviço de consultas periódicas. Bloqueios físicos do rádio e a política do BlueZ configurada de forma explícita continuam valendo.

A reinstalação do Wind OS que preserva as configurações anteriores também mantém o estado nativo de backlight e rfkill e a configuração existente do BlueZ, em vez de voltar a mesma máquina aos padrões de fábrica.
