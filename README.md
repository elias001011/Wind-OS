<p align="center">
  <img src="docs/banner.png" alt="Wind OS, an alternative to Windows that doesn't copy Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/elias001011/Wind-OS/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/elias001011/Wind-OS?label=version&color=2ea44f"></a>
  <img alt="Base: Debian Testing" src="https://img.shields.io/badge/base-Debian%20Testing-a80030">
  <img alt="Desktop: Wind" src="https://img.shields.io/badge/desktop-Wind-111111">
  <img alt="GPL-3.0 license" src="https://img.shields.io/badge/license-GPL--3.0-blue">
  <img alt="In public testing" src="https://img.shields.io/badge/status-public%20testing-orange">
</p>

<p align="center"><strong>English</strong> · <a href="README.pt-BR.md">Português</a></p>

<h1 align="center">Your computer, doing what you asked and nothing else</h1>

<p align="center">
Wind OS is a free operating system for everyday use and for playing.<br>
It installs next to Windows, it's light from the first minute, and it leaves every decision to you.
</p>

<p align="center">
  <a href="https://github.com/elias001011/Wind-OS/releases/latest"><strong>Download Wind OS</strong></a> ·
  <a href="#try-it-in-three-steps">How to try it</a> ·
  <a href="docs/manual.md">Manual</a>
</p>

<p align="center">
  <img src="docs/images/en/desktop.jpg" alt="The Wind OS desktop with a photo folder open, the music player and the system panel" width="100%">
</p>

> [!WARNING]
> **Wind OS is in public testing.** It starts, installs and updates, but it's new and hasn't run on many computers yet. Back up your files first, and don't make its debut on your only work computer. [See where it stands.](#where-it-stands)

## Why Wind OS

- **Nothing runs behind your back.** No automatic updates, no usage tracking, no store opening by itself.
- **You can go back.** The system keeps a copy of itself before every update and every package you install.
- **Moving in is easy.** It installs next to Windows and brings your files, photos and bookmarks along.
- **Ready to play.** Tuned for games, with Steam, Heroic and Lutris one tick away.
- **Free, and open.** No license to buy and no online account to create.

## A desktop of its own

[Wind](https://github.com/elias001011/Wind-DE) was made for this system: dock, start menu, workspaces that appear as you need them, and sound, network, music and notifications in one corner of the screen. Pure black, graphite or light, with the color you like.

<p align="center">
  <img src="docs/images/en/panel.jpg" alt="System panel with the music player, volume, brightness and quick buttons" width="420">
</p>

<p align="center"><a href="https://github.com/elias001011/Wind-DE"><strong>See everything Wind does</strong></a></p>

## Install it next to Windows

Drag the divider, decide how much room each system gets and keep both. When the computer starts, you pick which one to open. Prefer another place? Choose a single partition, free space or the whole disk.

<p align="center">
  <img src="docs/images/en/installer-disk.jpg" alt="Installer splitting the disk between Windows and Wind OS" width="85%">
</p>

You also choose the apps, one by one, and see where each comes from: **Debian**, **Flathub** or the **official site**. And nothing touches the disk before you read the summary and confirm.

<p align="center">
  <img src="docs/images/en/installer-apps.jpg" alt="Installer app list, with the origin of each app" width="49%">
  <img src="docs/images/en/installer-summary.jpg" alt="Installer summary with what changes on the disk" width="49%">
</p>

## Bring your files along

On the first start, **Bring files** finds the Windows or the Linux that's on the computer and copies your documents, photos, music, videos and bookmarks. The old system's disk is opened read-only, so nothing there changes, and passwords are never read.

## Ready to play

Tick what you use and start downloading: Steam, Heroic, Lutris, Discord and MangoHud are on the first-start list.

<p align="center">
  <img src="docs/images/en/games.jpg" alt="First-start screen with Steam, Heroic, Lutris, MangoHud, Discord and LinuxToys" width="85%">
</p>

- **Performance only when it counts.** GameMode speeds the computer up while the game asks for it, and then everything goes back to normal.
- **Memory that goes further.** Compressed memory and disk settings from CachyOS, a system known for games.
- **AMD and Intel graphics out of the box.** The drivers are already in the system. NVIDIA is there too, still experimental.

**Every game, set up its way:** a [Games](https://github.com/elias001011/Wind-DE#every-game-set-up-its-way) page in Settings, to choose the graphics card, MangoHud and GameMode of each game.

<p align="center">
  <img src="docs/images/en/games-page.jpg" alt="Games page in Settings, with the options of one game" width="85%">
  <br><sub>The page as it is, in a test session. The graphics cards listed are examples.</sub>
</p>

## Got a Windows program? Open it

Double-click the `.exe`. If there's a Linux version or a similar app, Wind OS shows you. If not, it opens the program through Proton, the same technology that runs Windows games on the Steam Deck, and each program sees only its own folder unless you say otherwise.

<p align="center">
  <img src="docs/images/en/windows-apps.jpg" alt="When opening the 7-Zip exe, the system suggests an app that is already installed" width="75%">
</p>

## Updates when you say so

One page shows what's new in the desktop, the system and your apps. You decide when, and whether it's everything or just one group. There's no need to download the ISO again.

<p align="center">
  <img src="docs/images/en/updates.jpg" alt="Updates page, with one group for the desktop and another for the system" width="85%">
</p>

## If something goes wrong, go back

- **A copy before every change.** Before installing, updating or removing packages, the system saves itself. If the new version misbehaves, choose the previous one when the computer starts.
- **A recovery that fixes things.** Go back to a copy, switch the kernel, free up space, or reinstall only the system and keep your files, accounts and apps.
- **Protection stays on.** Secure Boot doesn't have to be turned off to install.

## Windows and Wind OS, side by side

| | Windows 11 | Wind OS |
|---|---|---|
| **Updates** | Install on their own. You can pause them for up to 35 days¹ | Only when you ask |
| **Account** | Home, and Pro for personal use, need a Microsoft account to set up² | Only a name and password on your computer |
| **Usage data** | Sends at least the required diagnostic data³ | The system sends none |
| **An update went wrong** | Uninstall the update or use a restore point | Pick the previous copy when the computer starts |
| **Windows programs and games** | Run natively | Many run through Proton. Games with some kinds of anti-cheat, and programs that install their own driver, may not |
| **Price** | Paid license | Free |

<sub>According to Microsoft: ¹ [pausing updates](https://support.microsoft.com/en-us/help/4028233), ² [Windows 11 requirements](https://www.microsoft.com/en-us/windows/windows-11-specifications), ³ [diagnostics and privacy](https://support.microsoft.com/en-us/windows/privacy/diagnostics-feedback-and-privacy-in-windows). Checked in December 2026. Windows is a trademark of Microsoft, which has no connection with this project.</sub>

## Try it in three steps

1. **Download** the ISO from the [latest version](https://github.com/elias001011/Wind-OS/releases/latest). It's a single 1.9 GB file.
2. **Write it** to a USB drive of 4 GB or more, with Ventoy, Rufus or balenaEtcher. The drive is erased.
3. **Start the computer** from the drive and choose **Try it**. Nothing is written to the disk. When you want to stay, the installer is on the desktop.

It installs without internet too, with the essentials or with the full set, which includes LibreOffice and Thunderbird. With internet, you can also pick KDE Plasma or Cinnamon instead of Wind.

## Where it stands

Wind OS is at version 0.3, and we prefer to be clear about it.

- **Tested in virtual machines:** installing on a whole disk and next to a Windows partition, with and without Secure Boot, in English and Portuguese, updating, going back to a copy and recovering the system.
- **Still needs people testing:** real computers and laptops, graphics cards, Wi-Fi, suspend, games, large Windows programs, printers, and bringing files from a Windows in daily use.
- **Doesn't exist yet:** disk encryption in the installer.

## Join in

We're gathering developers and testers to build this system together. Try it on that spare computer, tell us [what worked and what broke](https://github.com/elias001011/Wind-OS/issues), and help decide what comes next.

- [Manual](docs/manual.md): apps, tweaks, recovery and how to turn a Debian Testing into Wind OS
- [Development](docs/development.md): what's inside, and how to build the packages and the ISO
- [Wind](https://github.com/elias001011/Wind-DE): the desktop, which also runs on its own

## License

Free software, under the [GPL-3.0](LICENSE). The programs that come with it keep their own licenses.
