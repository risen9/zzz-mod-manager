<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" alt="ZZZ Mod Manager icon" />

# ZZZ Mod Manager

**A fast, simple mod manager for Zenless Zone Zero and ZZMI, with a built-in GameBanana browser.**

Browse GameBanana inside the app, install with one click, switch mods on and off, and see every mod's hotkeys.

[![Latest release](https://img.shields.io/github/v/release/risen9/zzz-mod-manager?label=download&color=c8f03c)](https://github.com/risen9/zzz-mod-manager/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/risen9/zzz-mod-manager/build.yml?branch=main)](https://github.com/risen9/zzz-mod-manager/actions/workflows/build.yml)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0d0f14)

<img src="docs/screenshots/store.png" alt="Mods Store" width="900" />

</div>

## Features

- **Built-in Mods Store.** Browse, search and preview Zenless Zone Zero mods from **GameBanana** without leaving the app. The Dashboard shows what was updated recently and what's most liked.
- **Filter by agent.** Pick an agent to see only their mods, or filter by category (Character Skins, Bangboo Skins, UI, Other). Sort by likes, downloads, views, recently updated or newest, and hide mods you already have. New agents appear in the list as soon as GameBanana adds them.
- **One-click installs, with a choice of files.** Every card has a download button. Mods with several files (colour variants, optional add-ons) let you tick exactly the ones you want. The app unpacks `.zip`, `.7z` and `.rar` files, including archives inside archives and RAR5 archives with file references, finds the mod folder (the one with the `.ini`), and puts it in `ZZMI\Mods`. Archives with several versions of a mod ask which one to install.
- **Your existing mods, picked up automatically.** Every folder already in `ZZMI\Mods` shows up in My Mods the first time you open the app, and so does any folder you add by hand later. Nothing is moved or renamed until you change it.
- **Hotkeys for every mod.** The keyboard button on each mod lists its hotkeys, read from the `[Key…]` sections of its `.ini` files: the key, what it cycles or toggles, and the author's notes. Readme files in the mod folder and the GameBanana description are one tab away.
- **In-game hotkey overlay.** Press **Ctrl + Shift + H** while playing to see the hotkeys of every enabled mod on top of the game, and again to hide it. It never takes focus or clicks from the game. Change the key, side and opacity in Settings.
- **Enable or disable instantly.** Turning a mod off renames its folder to `DISABLED_<name>`, which ZZMI skips. Nothing is deleted, and it's the same convention XXMI and other ZZZ tools use. Filter My Mods by agent, enabled or disabled, or disable everything at once.
- **Conflict warnings.** The app compares the texture hashes mods replace. Turning on a mod that changes the same thing as one that's already on asks whether to swap them or keep both, and My Mods lists any clashing pairs.
- **Drag and drop.** Drop an archive or a mod folder anywhere on the window to install it.
- **Favorites.** Star mods to keep a shortlist, then show only your favorites in the store.
- **Profiles you can share.** Keep named sets of mods, such as "Swimsuits" or "Streaming-safe", and switch between them. Share a profile as a code, and a friend can import it to get the same mods.
- **Launch Modded / Launch Vanilla.** Both start the game through the XXMI Launcher. Vanilla turns every mod off first, and Modded puts your profile back.
- **Mod updates.** See which GameBanana mods have newer files and update them with one click. The old copy is replaced.
- **Downloads you can follow.** Progress for every download and a retry button when one fails.
- **Setup checks.** The app finds ZZMI on its own and checks for the XXMI Launcher and the `DISABLED*` rule in `d3dx.ini`.
- **Safe uninstalls and backups.** Uninstalled mods go to the Recycle Bin. Save the whole `Mods` folder to a zip and restore it later, and clear the download cache in one click.
- **Your look.** Pick an accent colour and collapse the sidebar to icons.
- **Auto-updates.** New versions install with one click, and each update is signature-checked.

<table>
  <tr>
    <td><img src="docs/screenshots/picker.png" alt="Choosing which files of a mod to install" /></td>
    <td><img src="docs/screenshots/hotkeys.png" alt="A mod's hotkeys" /></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/library.png" alt="My Mods with agents and profiles" /></td>
    <td><img src="docs/screenshots/dashboard.png" alt="Dashboard with recently updated and most liked mods" /></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/settings.png" alt="Settings" /></td>
    <td></td>
  </tr>
</table>

## Getting started

1. Install **ZZMI** with the [XXMI Launcher](https://github.com/SpectrumQT/XXMI-Launcher/releases) if you haven't already, and start the game through it once.
2. Download the latest **`ZZZ.Mod.Manager_x.y.z_x64-setup.exe`** from [Releases](https://github.com/risen9/zzz-mod-manager/releases/latest) and run it. No admin rights needed.
3. Open the app. It finds ZZMI on its own (usually `%APPDATA%\XXMI Launcher\ZZMI`). If it doesn't, go to **Settings → ZZMI → Browse…** and pick the folder that holds `d3dx.ini` and `Mods`.
4. Browse the **Mods Store**, press the download button on a mod (or drop an archive on the window), and hit **Launch Modded**.

Changed mods while the game is running? Press **F10** in game to reload them.

## How it works

ZZMI loads every mod folder inside `ZZMI\Mods`, except folders whose names start with `DISABLED` (`exclude_recursive = DISABLED*` in `d3dx.ini`). ZZZ Mod Manager:

| | |
| --- | --- |
| **Enabled mods** | are folders in `ZZMI\Mods`, where ZZMI loads them |
| **Disabled mods** | are the same folders renamed to `DISABLED_<name>`. Toggling is an instant rename, and ZZMI never loads them |
| **Existing mods** | any folder already in `Mods` (or added by hand later) is listed and can be toggled like the rest |
| **Uninstalled mods** | go to the Recycle Bin |
| **Settings & library** | `%APPDATA%\app.zzzmodmanager.desktop\`. Downloads are unpacked there too before they're moved into `Mods` |

The app only adds, renames and removes mod folders in `Mods`. It never edits `d3dx.ini`, ZZMI or the game.

## FAQ

**Can I get banned for using mods?**
HoYoverse doesn't support mods. Cosmetic mods through XXMI are widely used, but use them at your own risk. Use **Launch Vanilla** when you want a clean game.

**My mods were already in the Mods folder. Do I need to import them?**
No. They show up in My Mods by themselves, tagged by agent where the app can tell from the name. Mods installed from the store also remember their GameBanana page, so they can be updated and shared.

**Where do I find a mod's hotkeys?**
Press the keyboard button on the mod in **My Mods**. Keys only work while that agent is on screen. If the list is empty, check the **Readme** and **GameBanana page** tabs, since some authors only write them there.

**Can I see the keys while I'm in game?**
Yes. Keep the app open (minimized is fine) and press **Ctrl + Shift + H** in game. If the overlay doesn't show over the game, switch the game's display mode to windowed or borderless; nothing can draw over exclusive fullscreen except the game itself.

**Two mods for the same agent are on, and only one shows.**
They replace the same textures, so only one can win. My Mods lists clashing pairs with a button to turn one off, and turning on a clashing mod offers to swap.

**I keep my mods in sub-folders (e.g. `Mods\Ellen\…`).**
The app manages the top-level folders in `Mods`, so a sub-folder like `Mods\Ellen` shows up as one mod that turns all of its contents on or off together.

**How do I share my setup with a friend?**
In **My Mods**, pick the profile and press **Share** to copy its code. Your friend presses **Import** and pastes it. Only GameBanana mods go in the code, because the app doesn't know where other mods came from.

## Building from source

Requirements: [Node.js 22+](https://nodejs.org/), [pnpm](https://pnpm.io/), [Rust](https://rustup.rs/) and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev           # run the app in development mode
cd src-tauri && cargo test
pnpm tauri build         # installer: src-tauri/target/release/bundle/nsis
```

### Project layout

```
src/                     React + TypeScript UI (Tailwind CSS, Zustand, TanStack Query)
  lib/sources/           one adapter per mod site (GameBanana). Add new sites here
  lib/agents.ts          agent list and matching mods to agents
  pages/                 Dashboard, Mods Store, My Mods, Downloads, Settings
src-tauri/src/           Rust backend (Tauri 2)
  zzmi.rs                finding ZZMI and the XXMI Launcher, setup checks
  archive.rs             zip/7z/rar extraction, finding mod folders
  mods.rs                library, enable/disable, profiles, hotkeys, conflicts (unit-tested)
  gamebanana.rs          API client
  overlay.rs             in-game hotkey overlay window
  lib.rs                 commands, downloads, overlay hotkey
```

### Releasing

Add a `## vX.Y.Z` section to `CHANGELOG.md` with the patch notes (CI fails without one), bump `version` in `package.json`, and push to `main`. The notes become the release notes and show in the app's update prompt. GitHub Actions builds the installer, signs it with the `TAURI_SIGNING_PRIVATE_KEY` repository secret, and publishes a release with a `latest.json` that installed apps update from.

## Contributing

Bug reports and pull requests are welcome. Please open an [issue](https://github.com/risen9/zzz-mod-manager/issues) describing the problem: include your app version (Settings → About) and, for install problems, the mod's link.

## Credits

- Built alongside [Rivals Mod Manager](https://github.com/risen9/rivals-mod-manager-risen) and inspired by the design of [Deadlock Mod Manager](https://github.com/deadlock-mod-manager/deadlock-mod-manager). No code or branding was copied from it.
- Mods load through [XXMI / ZZMI](https://github.com/SpectrumQT/XXMI-Launcher). Mod data comes from the [GameBanana](https://gamebanana.com/games/19567) API. Thanks to the mod authors who make everything here possible.

---

<sub>ZZZ Mod Manager is a fan-made project and is not affiliated with or endorsed by HoYoverse, XXMI or GameBanana. Zenless Zone Zero is a trademark of its respective owners.</sub>
