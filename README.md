# Wind OS

Debian Testing com o ambiente [Wind](https://github.com/elias001011/Wind-DE), ajustes para jogos copiados do CachyOS e nada rodando sem você pedir. Em construção: ainda não há versão para baixar.

O kernel, os drivers e quase todos os programas são os do Debian, sem recompilar. O Wind OS é um punhado de pacotes por cima:

| Pacote | O que traz |
|---|---|
| `windos-base` | O nome do sistema e a regra de que o apt não procura nem instala nada sozinho |
| `windos-ajustes` | Memória comprimida, regras de disco, limite de escrita em pendrive, ntsync e o comando `game-performance` |
| `windos-aplicativos` | O catálogo de aplicativos, com a origem de cada um |
| `windos-sistema` | Kernel, firmware, vídeo, som, rede e codecs, sem ambiente gráfico |
| `windos-boas-vindas` | As boas-vindas do primeiro início, e `Trazer arquivos`: copia documentos, fotos e favoritos de um Windows ou de outro Linux do mesmo computador, sem escrever nada nele |
| `windos-wind` | A Wind, a tela de entrada e o que os aplicativos precisam para combinar com ela |
| `wind-wallpapers-wilma` | As fotos de fundo do Linux Mint 22, com licença própria |
| `windos-instalador` | As telas do instalador. Só vai no pendrive |
| `windos-jogos` | Opcional: vídeo em 32 bits, MangoHud e gamescope |

## Transformar um Debian Testing em Wind OS

Ponha em `dist/` o pacote da Wind (`wind_*_amd64.deb`) e rode:

```sh
./empacotar.sh
sudo ./instalar.sh
```

`--sem calculadora` deixa um aplicativo de fora, `--com steam` ou `--com steam:flathub` soma um, `--jogos` instala o `windos-jogos`, e `--sem-aplicativos` instala só o sistema e a Wind.

## Aplicativos e de onde vêm

`windos-aplicativos listar` mostra um selo para cada um: **Debian**, **Flathub** ou **Site oficial** (o repositório do próprio fabricante). O selo, a versão e o tamanho não são escritos à mão: `windos-aplicativos conferir` lê o que cada repositório assina, e falha se um pacote aparecer vindo de outro lugar. O que é escolha nossa fica em `pacotes/windos-aplicativos/raiz/usr/share/windos/catalogo/aplicativos.toml`.

Os aplicativos são instalados um a um, e não por um pacote que os amarra. Dá para desinstalar qualquer um sem levar o resto.

## Ajustes

`windos-ajustes` mostra cada ajuste e como está. `sudo windos-ajustes desligar zram` e `ligar` mudam um por vez, o que serve também para medir se ele ajuda. `paginas` e `split-lock` vêm desligados porque o efeito muda de jogo para jogo.

Na Steam, em Opções de inicialização, `game-performance %command%` põe o computador em modo desempenho só enquanto o jogo estiver aberto.

O que ficou de fora de propósito: `ananicy-cpp` e `sched-ext` (rodam o tempo todo), kernel próprio (perde a assinatura do Debian, que o Secure Boot pede) e pacotes recompilados.

## Nada em segundo plano

Os relógios do apt, do `man-db` e do `e2scrub` vêm parados. Continuam a cópia diária da lista de pacotes, a limpeza semanal do SSD (`fstrim`) e o acerto da hora pela internet. Não vêm `fwupd`, `unattended-upgrades` nem `snapd`.

## Testes

`testes/pacotes.sh` confere os pacotes dentro de um Debian Testing descartável, depois do `instalar.sh`. Ele remove e reinstala pacotes, então não rode no seu computador.
