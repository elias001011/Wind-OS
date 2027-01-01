# Wind OS manual

**English** · [Português](manual.pt-BR.md)

The details the front page leaves out. The presentation is in the [README](../README.md), the desktop has [its own manual](https://github.com/elias001011/Wind-DE/blob/main/docs/manual.md), and building from source is in [development](development.md).

## Applications and where they come from

`windos-aplicativos listar` shows a badge for each one: **Debian**, **Flathub** or **Official site** (the maker's own repository, or the project's release page). Badge, version and size are not typed by hand: `windos-aplicativos conferir` reads what each repository signs, and fails if a package shows up from somewhere else. What is our choice lives in `pacotes/windos-aplicativos/raiz/usr/share/windos/catalogo/aplicativos.toml`.

Apps that come from the project's own page, like Zenify and LinuxToys, arrive as the latest stable `.deb`, checked against the checksum the page publishes. Those update themselves and don't go through the Updates page.

Applications are installed one by one, not tied together by a metapackage. You can uninstall any of them without taking the rest along.

In Nemo, right-click a folder for **Open project in VS Code** and **Open project in terminal**. They use only installed programs and remember the folders explicitly opened in Wind’s Recent projects list. Nothing is searched for or downloaded automatically.

## Nothing in the background

Out of the box, nothing searches, downloads or installs on its own: the apt, `fwupd`, `man-db` and `e2scrub` timers ship stopped, and the store ships with automatic updates off. `unattended-upgrades` and `snapd` don't come at all. All that remains is the weekly SSD trim (`fstrim`), the daily package-list copy and clock sync.

## Partitioning by hand

In the installer, **Partition by hand** shows the disk as it is and as it will be. Each partition opens and shows what you can do with it: keep, make smaller, delete, use as the home folder (without formatting, with its files) or as swap. In free space you create the ones for Wind OS, the home folder and swap, with the size on a slider and Btrfs or ext4. On ext4 there are no system copies. Nothing is written before the summary, and the whole plan is checked again before the first change. The startup partition that already exists is reused; without one that fits, Wind OS sets aside 512 MB of its own room.

LVM, RAID, other formats and computers without UEFI stay in the full partition tool, on the same screen.

## Tweaks

`windos-ajustes` shows each tweak and its state. `sudo windos-ajustes desligar zram` and `ligar` flip one at a time, which also lets you measure whether it helps. `paginas` and `split-lock` ship off because the effect changes from game to game.

In Steam, under Launch Options, `game-performance %command%` puts the computer in performance mode only while the game is open.

Left out on purpose: `ananicy-cpp` and `sched-ext` (they run all the time), a custom kernel (it would lose Debian's signature, which Secure Boot requires) and recompiled packages.

Swap is only the compressed memory (zram). If you also want a file on disk, check "Reserve swap on disk" in the installer, or turn it on later in Wind's settings. It lives in the `@swap` subvolume, outside the system copies, and only kicks in when compressed memory fills up.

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

## Turn a Debian Testing into Wind OS

Put the Wind package (`wind_*_amd64.deb`) in `dist/` and run:

```sh
./empacotar.sh
sudo ./instalar.sh
```

`--sem calculadora` leaves an app out, `--com steam` or `--com steam:flathub` adds one, `--jogos` installs `windos-jogos`, and `--sem-aplicativos` installs only the system and Wind.

Screen brightness and keyboard backlight use Debian's device-specific `systemd-backlight@` service, which restores saved values during boot and saves them at normal shutdown. Wind OS does not disable it. External DDC monitors retain their brightness in their own firmware where supported. Bluetooth starts off on a new Wind OS installation; the Wind desktop remembers prior adapter changes without a polling service. Physical radio blocks and explicitly configured BlueZ policy remain authoritative.

A Wind OS reinstall that keeps the previous system settings also keeps the native backlight and rfkill state and the existing BlueZ configuration, rather than resetting the same machine to factory defaults.
