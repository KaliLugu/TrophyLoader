<div align="center">

**English** · [Français](README.fr.md)

<img src="assets/icon.png" width="112" alt="">

# Trophy Loader

**Install and manage your mods for TT Isle of Man: Ride on the Edge 3, in a few clicks.**

[![Available mods](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2FKaliLugu%2Ftt3-mod-db%2FHEAD%2Findex.json&query=%24.mods.length&label=available%20mods&color=b82a22)](https://github.com/KaliLugu/tt3-mod-db)
[![Downloads](https://img.shields.io/github/downloads/KaliLugu/TrophyLoader/total?label=downloads)](https://github.com/KaliLugu/TrophyLoader/releases)
[![Latest version](https://img.shields.io/github/v/release/KaliLugu/TrophyLoader?label=version)](https://github.com/KaliLugu/TrophyLoader/releases/latest)

### [⬇ Windows](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64-setup.exe) · [⬇ Linux](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-linux-x86_64)

</div>

## What Trophy Loader does

- **A mod catalog**: bikes, liveries, tracks… Pick one, click Install, you're ready.
- **Your library**: turn each mod on or off in one click, without ever touching the game files by hand.
- **Easy to undo**: the game's original files are backed up, so you can turn everything off whenever you want.
- **Your saves, safe**: back them up before trying a mod, restore them in two clicks.
- **Mods from anywhere**: drop a `.zip` into the window to add it.
- **Always up to date**: the launcher tells you when a mod, or Trophy Loader itself, has a new version.
- **The Ghostrider mod** one click away: a black GSX-R with no rider aids, on a long motorway.
- In English and French.

## Installation

### Windows

1. Download the installer [`trophy-loader-windows-x86_64-setup.exe`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64-setup.exe).
2. Run it: it installs Trophy Loader for your user only, without administrator rights, and adds it to the Start menu.

If Windows shows "Windows protected your PC", click **More info** then **Run anyway**: the program isn't signed, which is normal for a hobby project.

Prefer not to install anything? Download [`trophy-loader-windows-x86_64.exe`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-windows-x86_64.exe) instead, put it wherever you like and run it. To add it to the Start menu, go to **Settings** and click **Create** next to **Shortcut**.

### Linux (Steam / Proton)

1. Download [`trophy-loader-linux-x86_64`](https://github.com/KaliLugu/TrophyLoader/releases/latest/download/trophy-loader-linux-x86_64).
2. Make it executable (right click → Properties → "Allow executing as program", or `chmod +x trophy-loader-linux-x86_64`) and run it. To find it in your application menu, go to **Settings** and click **Create** next to **Shortcut**.
3. For mods that add code to the game (like the Ghostrider mod), in Steam: right click the game → Properties → Launch options, and paste:
   ```
   WINEDLLOVERRIDES="dinput8=n,b" %command%
   ```

## Getting started

1. Open **Settings** and pick the game folder (the one that contains `TT3.exe`).
2. Go to **Explore**, pick a mod and click **Install**.
3. Click **Apply to game** at the bottom of the window, then start the game.

The game must be closed while Trophy Loader applies the mods.

The interface starts in French: switch it to English in **Paramètres** → **Langue**.

## Mods

Every mod in the catalog comes from the [TT3 mod database](https://github.com/KaliLugu/tt3-mod-db): it only links to its authors' pages, and mods are downloaded from there.

**Made a mod?** [Add it to the catalog](https://github.com/KaliLugu/tt3-mod-db/issues/new?template=1-add-mod.yml): fill in one form, and it shows up in Trophy Loader a few minutes later.

Problem with a mod? [Report it](https://github.com/KaliLugu/tt3-mod-db/issues/new?template=2-report-mod.yml).

## Progress

- [x] Mod library, one-click toggles, modpacks
- [x] Online catalog with mod installs and updates
- [x] Mods that add code to the game (built-in mod loader)
- [x] Ghostrider mod
- [x] Automatic Trophy Loader updates
- [x] Windows and Linux
- [x] First public release (v0.2.0)

An idea, a bug? [Open an issue](https://github.com/KaliLugu/TrophyLoader/issues/new).

## Growing

A ⭐ on this repository helps other players find it.

<a href="https://www.star-history.com/?repos=kalilugu%2Ftrophyloader&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=kalilugu%2Ftrophyloader&type=Date&theme=dark&legend=top-left">
    <img alt="Star history of the project" src="https://api.star-history.com/svg?repos=kalilugu%2Ftrophyloader&type=Date&legend=top-left">
  </picture>
</a>

---

<sub>Trophy Loader is a fan project, not affiliated with the game's publishers. To build from source on Linux: `./install.sh`.</sub>
