# Patch notes

Every release needs a `## vX.Y.Z` section here before its version is bumped in
`package.json`. CI refuses to build a new version without one. That section
becomes the GitHub release notes, the notes in the in-app update prompt, and
the "What's new" window shown after updating. Write for players, not
developers: what changed for them, in plain words.

## v0.2.2

### New
- **ShaderFixes mods install now.** Mods like Censor Remover that ship a `ShaderFixes` folder instead of an `.ini` used to be rejected with "No .ini files found". Their files now go into `ZZMI\ShaderFixes` while the mod is on, and are removed when you turn it off, launch vanilla, or uninstall it. Files you put there by hand are never touched.
- **Patch notes.** Each update now comes with notes like these: in the update prompt, in a "What's new" window after updating, and under Settings > About.

### Fixed
- Clicking **Install** now says "Downloading…" right away. Before, nothing showed until the whole download had finished.
- Clicking Install twice no longer downloads the same file twice. The second click tells you it's already downloading.

## v0.2.1

### Fixed
- Opening the hotkey overlay froze the app on Windows, so Install and other buttons stopped working until you restarted.

## v0.2.0

### New
- **In-game hotkey overlay.** Press Ctrl + Shift + H while playing to see the hotkeys of every enabled mod over the game. You can change the key, screen side and opacity in Settings.

## v0.1.1

### Fixed
- Some RAR archives failed to extract.

## v0.1.0

- First release: ZZMI mod manager with a GameBanana store, profiles, hotkey lists and conflict warnings.
