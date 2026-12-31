# Wind OS development

**English** · [Português](development.pt-BR.md)

The kernel, the drivers and almost every program come from Debian. This page is about the pieces that are ours. The presentation is in the [README](../README.md) and the user manual is [here](manual.md).

## Under the hood

The kernel, drivers and almost every program come from Debian, not recompiled. Wind OS is a handful of packages on top:

| Package | What it brings |
|---|---|
| `windos-base` | The system's name and the rule that apt never searches or installs anything on its own |
| `windos-ajustes` | Compressed memory, disk rules, USB write limits, ntsync and the `game-performance` command |
| `windos-aplicativos` | The application catalog, with each app's origin |
| `windos-sistema` | Kernel, firmware, graphics, sound, network and codecs, no desktop |
| `windos-boas-vindas` | First-boot welcome (look, dock, automations, weather, games and a tour of Wind), plus **Bring my files**: copies documents, photos and bookmarks from a Windows or another Linux on the same computer, writing nothing to it |
| `windos-wind` | Wind, the login screen and what apps need to match it |
| `wind-wallpapers-wilma` | Linux Mint 22 wallpapers, under their own license |
| `windos-instalador` | The installer screens. USB stick only |
| `windos-janela` | The installer window frame, with four rounded corners. USB stick only |
| `windos-copia` | A copy of the system before every update, and rolling back to it from the boot menu |
| `windos-partida` | Debian's signed GRUB, so Secure Boot stays on |
| `windos-windows` | Opens Windows programs through Proton, plus downloaded `.deb`, AppImage and scripts |
| `windos-kde`, `windos-cinnamon`, `windos-xfce`, `windos-gnome` | Other desktops instead of Wind. The installer downloads them when chosen |
| `windos-jogos` | Optional: 32-bit graphics, MangoHud and gamescope |

## Build the ISO

On Ubuntu 24.04 or newer, Linux Mint 22 or Debian 13, with 12 GB free and the packages ready in `dist/`:

```sh
sudo sh iso/montar-aqui.sh
```

The same ISO is also built by this repository's **ISO** action, which puts the files in the release you point it at.

It installs any missing tools (`mmdebstrap`, `squashfs-tools`, `xorriso`, `mtools`, `dosfstools`, `attr`, `rsync` and `debian-archive-keyring`), downloads about 1.5 GB from Debian, Brave and Zenify, and leaves the ISO and its SHA-256 in the project folder. It touches no disk or partition.

The real work is `iso/montar.sh`, and its first comment explains the options. Three layers: the system, Wind with the basic apps, and what only the USB stick uses.

To build the packages too, run `./empacotar.sh` first, with the Wind package in `dist/`. `windos-boas-vindas` and `windos-windows` are Rust and need `cargo`, `libgtk-4-dev` and `libgtk4-layer-shell-dev` from Debian Testing: without them, whatever package is already in `dist/` is used. `windos-janela` is C++ and needs `g++` and `qt6-base-dev`.

## Updates

Once installed, Wind OS receives new versions through the Updates page, from this repository's releases. How to publish one is in [publicar/LEIA-ME.md](../publicar/LEIA-ME.md) (in Portuguese).

## Tests

`testes/pacotes.sh` checks the packages inside a disposable Debian Testing, after `instalar.sh`. It removes and reinstalls packages, so do not run it on your computer. In a disposable VM, explicitly set `WINDOS_TESTE_DESCARTAVEL=1`. The VM driver accepts regular disk image files only and requires a new empty or previously marked test folder. `testes/vm.py` boots the ISO or a disk in a virtual machine and drives it.

## License

GPL-3.0-only, same as Wind. The text is in [LICENSE](../LICENSE). The `wind-wallpapers-wilma` photos are from Unsplash under their own license, and each installed program keeps its own.

## Screenshots

The pictures in the README are real, with no retouching. The installer ones come from the 0.2.0 ISO, running in a virtual machine; the "Windows" on that disk is a test partition. The others come from the same system, in a session with no monitor where the battery, the Wi-Fi and the Bluetooth are simulated. The account is an example one, and the photos on screen ship with the system. The Games page comes from the Wind 0.11.0 code, with simulated graphics cards.
