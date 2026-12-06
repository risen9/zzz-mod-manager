# ZZZ Mod Manager

A Windows mod manager for **Zenless Zone Zero** that installs mods into **ZZMI** (the XXMI Launcher's ZZZ model importer). Browse and install GameBanana mods in one click, switch mods on and off, keep profiles, and see each mod's hotkeys.

## Features

- **Uses the mods you already have.** Every folder in `ZZMI\Mods` shows up in My Mods automatically, including ones you add by hand later.
- **On/off without deleting.** A mod is turned off by renaming its folder to `DISABLED_<name>`, which ZZMI's `d3dx.ini` skips (`exclude_recursive = DISABLED*`). Same convention as XXMI and other managers.
- **GameBanana store** with search, agent and category filters, sorting, favorites, and one-click installs. Archives with several versions ask which one to install.
- **Hotkeys and readme per mod**, read from the mod's `.ini` `[Key…]` sections and its text files, plus the GameBanana description.
- **Conflict check**: warns when two enabled mods replace the same textures (same hash) and offers to swap.
- **Profiles** with share codes, **Launch Modded / Launch Vanilla** through the XXMI Launcher, update checks for GameBanana mods, backup and restore of the Mods folder.
- Uninstalled mods go to the Recycle Bin.
- Install from `.zip`, `.7z` or `.rar`, or drag an archive or mod folder onto the window.
- The app updates itself from GitHub Releases.

Press **F10** in game to reload mods after changing them.

## Install

Download the latest `ZZZ Mod Manager_x.y.z_x64-setup.exe` from [Releases](../../releases/latest). The app finds ZZMI under `%APPDATA%\XXMI Launcher\ZZMI` on its own; otherwise pick the folder in Settings.

## Development

Tauri 2 + React 19 + TypeScript + Tailwind 4.

```
pnpm install
pnpm tauri dev
cd src-tauri && cargo test
```

Pushing a new `version` in `package.json` to `main` builds the installer on GitHub Actions and publishes a release. The `TAURI_SIGNING_PRIVATE_KEY` secret signs the auto-update files.

Fan-made, not affiliated with HoYoverse, XXMI or GameBanana. Mods are used at your own risk.
