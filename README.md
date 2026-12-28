<p align="center">
  <img src="docs/banner.png" alt="Wind OS — an alternative to Windows that doesn't copy Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/elias001011/Wind-OS/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/elias001011/Wind-OS?label=version&color=2ea44f"></a>
  <img alt="Base: Debian Testing" src="https://img.shields.io/badge/base-Debian%20Testing-a80030">
  <img alt="Desktop: Wind" src="https://img.shields.io/badge/desktop-Wind-111111">
  <img alt="License GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="Under construction" src="https://img.shields.io/badge/status-under%20construction-orange">
</p>

<p align="center"><strong>English</strong> · <a href="README.pt-BR.md">Português</a></p>

<h3 align="center">Light and optimized from the start. Beautiful without being heavy.<br>And it never treats you like you're dumb.</h3>

> [!WARNING]
> **It's not ready — and that's why you're reading this.** Wind OS is days old. It already boots, installs alongside what you have and updates itself through the Updates page, but it still needs testing on real hardware. We're calling a **rebellion** of developers and testers to break it, complain with good reason, and build it together. If you want a system that respects you, this is the invitation.

## Why it stands out

| | |
|---|---|
| 🪶 **Truly light** | Kernel, drivers and programs come from Debian, not recompiled, no decoration piled on top. Wind OS is a handful of packages — and each one can be removed. |
| 🤫 **Nothing in the background** | Out of the box, nothing searches, downloads or installs on its own. No `snapd`, no automatic updates, no store waking up by itself. What ships off doesn't exist until you turn it on. |
| 🖐️ **You're in charge** | Updates only in **Settings → Updates**, when you ask, split into Wind DE, Wind OS, system and applications. |
| 🛟 **A copy before anything changes** | Before installing, updating or removing packages, the system keeps a copy of itself. Something broke? Roll back from the boot menu. |
| 🪟 **Leave Windows without losing anything** | Installs **alongside** Windows or another Linux, erasing nothing — and **Bring my files** copies documents, photos and bookmarks from the old system without writing to it. |
| 🎮 **Gaming taken seriously** | Tweaks copied from CachyOS, compressed memory, `game-performance`, Windows programs through Proton, and a game catalog that shows where each one comes from. |
| 🔐 **Secure Boot stays on** | Debian's signed GRUB and kernels only from the signed repository. No turning off protection to install. |
| 🧭 **Origin in plain sight** | Every app in the catalog shows where it comes from — **Debian**, **Flathub** or **Official site** — read from the real repositories, not typed by hand. |
| 🎨 **Beautiful without copying anyone** | Its own desktop, [Wind](https://github.com/elias001011/Wind-DE): dock, system island, workspaces that appear as you use them. Not a theme over someone else's desktop. |
| 🧩 **Other desktops if you want** | The installer can pick KDE or Cinnamon instead of Wind. The focus is Wind OS + Wind, but the choice is yours. |

## Screenshots

<p align="center">
  <img src="docs/desktop.jpg" alt="Wind desktop with the dock, the system island and the music player" width="100%">
  <br><em>The Wind desktop: dock below, system island and music player on the right.</em>
</p>

<p align="center">
  <img src="docs/installer-apps.jpg" alt="Installer choosing applications, each with its origin" width="49%">
  <img src="docs/installer-summary.jpg" alt="Installer summary showing exactly what changes on the disk" width="49%">
  <br><em>The installer: pick your apps (the colored dot says where each comes from) and see exactly what changes on the disk before anything happens.</em>
</p>

## Windows × Wind OS

| | Windows | Wind OS |
|---|---|---|
| Updates | Whenever it wants, sometimes mid-work | When **you** ask, on one page |
| Account | Pushed during install | None. The computer is yours |
| Things running on their own | Plenty, hidden | Nothing beyond the essentials — and you can see it |
| An update goes wrong | Hope and reinstall | Roll back to the previous copy from the boot menu |
| Your files from the old system | Your problem | The installer brings them along |
| Look and feel | Whatever it decided | Yours: theme, color, dock, workspaces |
| Price and owner | License, account, telemetry | Free (GPL-3.0), no owner |

## Try it

The ISO lives in the [latest release](https://github.com/elias001011/Wind-OS/releases/latest), in parts (GitHub limits each file to 2 GB): download them all, join them in order as the included `LEIA-ME-ISO.txt` explains, check the checksum and write it to a USB stick. You can **try without installing** or **install alongside** what you already have.

> [!CAUTION]
> New system, installer touching partitions: back up before installing and don't debut it on your only work machine. USB stick and virtual machine first.

Once installed, it updates through the **Updates** page — no new ISO to download. Wind and Wind OS versions arrive separately, signed, from the two projects' releases.

Already on Debian Testing and just want to convert? See [Turn a Debian Testing into Wind OS](#turn-a-debian-testing-into-wind-os).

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
| `windos-kde`, `windos-cinnamon` | Other desktops instead of Wind. The installer downloads them when chosen |
| `windos-jogos` | Optional: 32-bit graphics, MangoHud and gamescope |

## Turn a Debian Testing into Wind OS

Put the Wind package (`wind_*_amd64.deb`) in `dist/` and run:

```sh
./empacotar.sh
sudo ./instalar.sh
```

`--sem calculadora` leaves an app out, `--com steam` or `--com steam:flathub` adds one, `--jogos` installs `windos-jogos`, and `--sem-aplicativos` installs only the system and Wind.

## Applications and where they come from

`windos-aplicativos listar` shows a badge for each one: **Debian**, **Flathub** or **Official site** (the maker's own repository, or the project's release page). Badge, version and size are not typed by hand: `windos-aplicativos conferir` reads what each repository signs, and fails if a package shows up from somewhere else. What is our choice lives in `pacotes/windos-aplicativos/raiz/usr/share/windos/catalogo/aplicativos.toml`.

Apps that come from the project's own page, like Zenify and LinuxToys, arrive as the latest stable `.deb`, checked against the checksum the page publishes. Those update themselves and don't go through the Updates page.

Applications are installed one by one, not tied together by a metapackage. You can uninstall any of them without taking the rest along.

## Tweaks

`windos-ajustes` shows each tweak and its state. `sudo windos-ajustes desligar zram` and `ligar` flip one at a time, which also lets you measure whether it helps. `paginas` and `split-lock` ship off because the effect changes from game to game.

In Steam, under Launch Options, `game-performance %command%` puts the computer in performance mode only while the game is open.

Left out on purpose: `ananicy-cpp` and `sched-ext` (they run all the time), a custom kernel (it would lose Debian's signature, which Secure Boot requires) and recompiled packages.

Swap is only the compressed memory (zram). If you also want a file on disk, check "Reserve swap on disk" in the installer, or turn it on later in Wind's settings. It lives in the `@swap` subvolume, outside the system copies, and only kicks in when compressed memory fills up.

## Nothing in the background

Out of the box, nothing searches, downloads or installs on its own: the apt, `fwupd`, `man-db` and `e2scrub` timers ship stopped, and the store ships with automatic updates off. `unattended-upgrades` and `snapd` don't come at all. All that remains is the weekly SSD trim (`fstrim`), the daily package-list copy and clock sync.

## When something goes wrong

- **Copies:** before installing, updating or removing packages, the system keeps a copy of itself (Btrfs, without duplicating data). They show up in the boot menu and expire on their own after a while. Your home folder is not in them.
- **Previous kernel:** kept around, and the computer falls back to the menu if the new one won't boot.
- **Reserved space:** 1 GB stays reserved. With a full disk, it's released at boot and the system opens.
- **Recovery:** in the boot menu and on the USB stick. Roll back to a copy, switch kernels, free space, fix packages, open a terminal or reinstall only the system, keeping files, accounts and applications.

### What protects Recovery

- It asks for an administrator password of the installed system before reading or changing anything, and waits longer after each wrong password.
- The screen runs in a powerless account, with no other terminals. Actions are a fixed list with checked data, and the helper only answers after the password.
- Editing the boot menu requires a password nobody has: it's drawn at install time and never stored. Without that, adding one word would make anyone an administrator.
- Kernels come only from Debian's signed repository, and Secure Boot keeps holding.

Without encryption, anyone holding the computer can boot from another USB stick or pull the disk and read the files. No lock screen prevents that, on any system.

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

Once installed, Wind OS receives new versions through the Updates page, from this repository's releases. How to publish one is in [publicar/LEIA-ME.md](publicar/LEIA-ME.md) (in Portuguese).

## Tests

`testes/pacotes.sh` checks the packages inside a disposable Debian Testing, after `instalar.sh`. It removes and reinstalls packages, so don't run it on your computer. `testes/vm.py` boots the ISO or a disk in a virtual machine and drives it.

## License

GPL-3.0-only, same as Wind. The text is in [LICENSE](LICENSE). The `wind-wallpapers-wilma` photos are from Unsplash under their own license, and each installed program keeps its own.
