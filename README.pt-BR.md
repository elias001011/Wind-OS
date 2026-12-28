<p align="center">
  <img src="docs/banner.pt-BR.png" alt="Wind OS — uma alternativa ao Windows que não copia o Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/elias001011/Wind-OS/releases/latest"><img alt="Versão mais nova" src="https://img.shields.io/github/v/release/elias001011/Wind-OS?label=vers%C3%A3o&color=2ea44f"></a>
  <img alt="Base: Debian Testing" src="https://img.shields.io/badge/base-Debian%20Testing-a80030">
  <img alt="Ambiente: Wind" src="https://img.shields.io/badge/ambiente-Wind-111111">
  <img alt="Licença GPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0-blue">
  <img alt="Em construção" src="https://img.shields.io/badge/estado-em%20constru%C3%A7%C3%A3o-orange">
</p>

<p align="center"><a href="README.md">English</a> · <strong>Português</strong></p>

<h3 align="center">Leve e otimizado desde o começo. Bonito sem ser pesado.<br>E sem te tratar como burro.</h3>

<p align="center"><em>An alternative to Windows that doesn't copy Windows — light, beautiful, and it never treats you like you're dumb. Nothing runs, downloads or updates unless you ask.</em></p>

> [!WARNING]
> **Não está pronto — e é por isso que você está lendo isto.** O Wind OS tem dias de vida. Ele já liga, instala ao lado do que você tem e se atualiza sozinho pela página Atualizações, mas falta testar em hardware de verdade. Estamos chamando uma **rebelião** de desenvolvedores e testers para quebrar, reclamar com fundamento e construir junto. Se você quer um sistema que te respeita, esse é o convite.

## Por que ele se destaca

| | |
|---|---|
| 🪶 **Leve de verdade** | Kernel, drivers e programas são os do Debian, sem recompilar e sem enfeite por cima. O Wind OS é um punhado de pacotes — e cada um pode sair. |
| 🤫 **Nada em segundo plano** | De fábrica, nada procura, baixa ou instala sozinho. Sem `snapd`, sem atualização automática, sem loja ligando sozinha. O que vem desligado não existe até você ligar. |
| 🖐️ **Você manda** | Atualização só em **Configurações → Atualizações**, quando você pede, separada em Wind DE, Wind OS, sistema e aplicativos. |
| 🛟 **Cópia antes de mexer** | Antes de instalar, atualizar ou remover pacotes, o sistema guarda uma cópia de si mesmo. Deu ruim? Volta pelo menu de ligar. |
| 🪟 **Sai do Windows sem perder nada** | Instala **ao lado** do Windows ou de outro Linux, sem apagar nada — e o **Trazer arquivos** copia documentos, fotos e favoritos do sistema antigo, sem escrever nele. |
| 🎮 **Jogo levado a sério** | Ajustes copiados do CachyOS, memória comprimida, `game-performance`, programas de Windows pelo Proton e catálogo de jogos com a origem de cada um. |
| 🔐 **Secure Boot continua ligado** | GRUB assinado do Debian e kernel só do repositório assinado. Nada de desligar a proteção para instalar. |
| 🧭 **Origem na cara** | Cada aplicativo do catálogo mostra de onde vem — **Debian**, **Flathub** ou **Site oficial** — lido dos repositórios de verdade, não escrito à mão. |
| 🎨 **Bonito sem copiar ninguém** | Ambiente próprio, a [Wind](https://github.com/elias001011/Wind-DE): dock, ilha do sistema, áreas de trabalho que nascem conforme o uso. Não é tema por cima de outro ambiente. |
| 🧩 **Outros ambientes, se quiser** | No instalador dá para escolher KDE ou Cinnamon no lugar da Wind. O foco é Wind OS + Wind, mas a escolha é sua. |

## Capturas de tela

<p align="center">
  <img src="docs/desktop.jpg" alt="Área de trabalho da Wind, com dock, ilha do sistema e tocador de música" width="100%">
  <br><em>A área de trabalho da Wind: dock embaixo, ilha do sistema e tocador de música à direita.</em>
</p>

<p align="center">
  <img src="docs/installer-apps.jpg" alt="Instalador escolhendo aplicativos, cada um com a origem" width="49%">
  <img src="docs/installer-summary.jpg" alt="Resumo do instalador mostrando exatamente o que muda no disco" width="49%">
  <br><em>O instalador: escolha os aplicativos (o ponto colorido diz de onde cada um vem) e veja exatamente o que muda no disco antes de qualquer coisa acontecer.</em>
</p>

## Windows × Wind OS

| | Windows | Wind OS |
|---|---|---|
| Atualização | Quando ele quer, às vezes no meio do trabalho | Quando **você** pede, numa página só |
| Conta | Empurrada na instalação | Nenhuma. O computador é seu |
| Coisas rodando sozinhas | Um monte, escondidas | Nada além do essencial — e dá para ver |
| Deu ruim numa atualização | Torcer e reinstalar | Voltar à cópia anterior pelo menu de ligar |
| Seus arquivos do sistema antigo | Problema seu | O instalador traz junto |
| Visual | O que ele decidiu | O seu: tema, cor, dock, áreas |
| Preço e dono | Licença, conta, telemetria | Livre (GPL-3.0), sem dono |

## Testar

A ISO fica na [versão mais nova](https://github.com/elias001011/Wind-OS/releases/latest), em partes (o GitHub limita cada arquivo a 2 GB): baixe todas, junte na ordem como diz o `LEIA-ME-ISO.txt` que vai junto, confira a soma e grave num pendrive. Dá para **testar sem instalar** ou **instalar ao lado** do que já existe.

> [!CAUTION]
> Sistema novo, instalador mexendo em partição: faça backup antes de instalar e não estreie na sua única máquina de trabalho. Pendrive e máquina virtual primeiro.

Instalado, ele se atualiza pela página **Atualizações** — não precisa baixar ISO nova. As versões da Wind e do Wind OS chegam separadas, assinadas, das releases dos dois projetos.

Já usa Debian Testing e quer só transformar? Veja [Transformar um Debian Testing em Wind OS](#transformar-um-debian-testing-em-wind-os).

## Por dentro

O kernel, os drivers e quase todos os programas são os do Debian, sem recompilar. O Wind OS é um punhado de pacotes por cima:

| Pacote | O que traz |
|---|---|
| `windos-base` | O nome do sistema e a regra de que o apt não procura nem instala nada sozinho |
| `windos-ajustes` | Memória comprimida, regras de disco, limite de escrita em pendrive, ntsync e o comando `game-performance` |
| `windos-aplicativos` | O catálogo de aplicativos, com a origem de cada um |
| `windos-sistema` | Kernel, firmware, vídeo, som, rede e codecs, sem ambiente gráfico |
| `windos-boas-vindas` | As boas-vindas do primeiro início (visual, dock, automações, clima, jogos e um passeio pela Wind), e `Trazer arquivos`: copia documentos, fotos e favoritos de um Windows ou de outro Linux do mesmo computador, sem escrever nada nele |
| `windos-wind` | A Wind, a tela de entrada e o que os aplicativos precisam para combinar com ela |
| `wind-wallpapers-wilma` | As fotos de fundo do Linux Mint 22, com licença própria |
| `windos-instalador` | As telas do instalador. Só vai no pendrive |
| `windos-janela` | A moldura das janelas do instalador, com os quatro cantos redondos. Só vai no pendrive |
| `windos-copia` | Uma cópia do sistema antes de cada atualização, e a volta a ela pelo menu de ligar |
| `windos-partida` | O GRUB assinado do Debian, para o Secure Boot continuar ligado |
| `windos-windows` | Abre programas de Windows pelo Proton, e os `.deb`, AppImage e scripts baixados |
| `windos-kde`, `windos-cinnamon` | Outros ambientes no lugar da Wind. O instalador os baixa quando a pessoa escolhe |
| `windos-jogos` | Opcional: vídeo em 32 bits, MangoHud e gamescope |

## Transformar um Debian Testing em Wind OS

Ponha em `dist/` o pacote da Wind (`wind_*_amd64.deb`) e rode:

```sh
./empacotar.sh
sudo ./instalar.sh
```

`--sem calculadora` deixa um aplicativo de fora, `--com steam` ou `--com steam:flathub` soma um, `--jogos` instala o `windos-jogos`, e `--sem-aplicativos` instala só o sistema e a Wind.

## Aplicativos e de onde vêm

`windos-aplicativos listar` mostra um selo para cada um: **Debian**, **Flathub** ou **Site oficial** (o repositório do próprio fabricante, ou a página de versões do projeto). O selo, a versão e o tamanho não são escritos à mão: `windos-aplicativos conferir` lê o que cada repositório assina, e falha se um pacote aparecer vindo de outro lugar. O que é escolha nossa fica em `pacotes/windos-aplicativos/raiz/usr/share/windos/catalogo/aplicativos.toml`.

Quem vem da página do próprio projeto, como o Zenify e o LinuxToys, entra pelo `.deb` da última versão estável, conferido com a soma que a página publica. Esses se atualizam por conta própria e não passam pela página Atualizações.

Os aplicativos são instalados um a um, e não por um pacote que os amarra. Dá para desinstalar qualquer um sem levar o resto.

## Ajustes

`windos-ajustes` mostra cada ajuste e como está. `sudo windos-ajustes desligar zram` e `ligar` mudam um por vez, o que serve também para medir se ele ajuda. `paginas` e `split-lock` vêm desligados porque o efeito muda de jogo para jogo.

Na Steam, em Opções de inicialização, `game-performance %command%` põe o computador em modo desempenho só enquanto o jogo estiver aberto.

O que ficou de fora de propósito: `ananicy-cpp` e `sched-ext` (rodam o tempo todo), kernel próprio (perde a assinatura do Debian, que o Secure Boot pede) e pacotes recompilados.

O swap é só a memória comprimida (zram). Quem quiser também um arquivo no disco marca "Reservar swap no disco" no instalador, ou liga depois nas configurações da Wind. Ele fica no subvolume `@swap`, fora das cópias do sistema, e só entra em uso quando a memória comprimida enche.

## Nada em segundo plano

De fábrica, nada procura, baixa ou instala sozinho: os relógios do apt, do `fwupd`, do `man-db` e do `e2scrub` vêm parados, e a loja vem com as atualizações automáticas desligadas. `unattended-upgrades` e `snapd` não vêm. Continuam só a limpeza semanal do SSD (`fstrim`), a cópia diária da lista de pacotes e o acerto da hora.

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

## Montar a ISO

Em um Ubuntu 24.04 ou mais novo, Linux Mint 22 ou Debian 13, com 12 GB livres e os pacotes já prontos em `dist/`:

```sh
sudo sh iso/montar-aqui.sh
```

A mesma ISO também é montada pela ação **ISO** deste repositório, que põe os arquivos na release indicada.

Ele instala as ferramentas que faltarem (`mmdebstrap`, `squashfs-tools`, `xorriso`, `mtools`, `dosfstools`, `attr`, `rsync` e `debian-archive-keyring`), baixa perto de 1,5 GB do Debian, da Brave e do Zenify e deixa a ISO e o SHA-256 na pasta do projeto. Não mexe em disco nem em partição.

Quem faz o trabalho é o `iso/montar.sh`, e o primeiro comentário dele explica as opções. São três camadas: o sistema, a Wind com os aplicativos básicos, e o que só o pendrive usa.

Para fazer também os pacotes, rode `./empacotar.sh` antes, com o pacote da Wind em `dist/`. `windos-boas-vindas` e `windos-windows` são em Rust e precisam de `cargo`, `libgtk-4-dev` e `libgtk4-layer-shell-dev` do Debian Testing: sem eles, vale o pacote que já estiver em `dist/`. O `windos-janela` é em C++ e precisa de `g++` e `qt6-base-dev`.

## Atualizações

Depois de instalado, o Wind OS recebe versões novas pela página Atualizações, das releases deste repositório. Como publicar uma está em [publicar/LEIA-ME.md](publicar/LEIA-ME.md).

## Testes

`testes/pacotes.sh` confere os pacotes dentro de um Debian Testing descartável, depois do `instalar.sh`. Ele remove e reinstala pacotes, então não rode no seu computador. `testes/vm.py` liga a ISO ou um disco em uma máquina virtual e manda nela.

## Licença

GPL-3.0-only, a mesma da Wind. O texto está em [LICENSE](LICENSE). As fotos do pacote `wind-wallpapers-wilma` são do Unsplash e têm licença própria, e cada programa instalado mantém a sua.
