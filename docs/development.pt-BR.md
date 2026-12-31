# Desenvolvimento do Wind OS

[English](development.md) · **Português**

O kernel, os drivers e quase todos os programas são os do Debian. Esta página é sobre as peças que são nossas. A apresentação está no [README](../README.pt-BR.md) e o manual de uso está [aqui](manual.pt-BR.md).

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
| `windos-kde`, `windos-cinnamon`, `windos-xfce`, `windos-gnome` | Outros ambientes no lugar da Wind. O instalador os baixa quando a pessoa escolhe |
| `windos-jogos` | Opcional: vídeo em 32 bits, MangoHud e gamescope |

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

Depois de instalado, o Wind OS recebe versões novas pela página Atualizações, das releases deste repositório. Como publicar uma está em [publicar/LEIA-ME.md](../publicar/LEIA-ME.md).

## Testes

`testes/pacotes.sh` confere os pacotes dentro de um Debian Testing descartável, depois do `instalar.sh`. Ele remove e reinstala pacotes, então não rode no seu computador. Na VM descartável, defina explicitamente `WINDOS_TESTE_DESCARTAVEL=1`. O controlador de VM aceita apenas arquivos de imagem de disco regulares e exige uma pasta de teste vazia ou já marcada. `testes/vm.py` liga a ISO ou um disco em uma máquina virtual e manda nela.

## Licença

GPL-3.0-only, a mesma da Wind. O texto está em [LICENSE](../LICENSE). As fotos do pacote `wind-wallpapers-wilma` são do Unsplash e têm licença própria, e cada programa instalado mantém a sua.

## Capturas de tela

As imagens do README são reais, sem retoque. As do instalador são da ISO 0.2.0, rodando em uma máquina virtual; o "Windows" daquele disco é uma partição de teste. As outras são do mesmo sistema, em uma sessão sem monitor em que a bateria, o Wi-Fi e o Bluetooth são simulados. A conta é de exemplo, e as fotos que aparecem na tela vêm no sistema. A página Jogos é do código da Wind 0.11.0, com placas de vídeo simuladas.
