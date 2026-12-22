# Patch notes

Every release needs a `## vX.Y.Z` section here before its version is bumped in
`package.json`. CI refuses to build a new version without one. That section
becomes the GitHub release notes, the notes in the in-app update prompt, and
the "What's new" window shown after updating. Write for players, not
developers: what changed for them, in plain words.

## v0.3.1

### Fixed
- **Mods keep their variant choices when you turn them off and on.** Outfit toggles and other settings a mod remembers (saved in `d3dx_user.ini`) used to reset to the mod's defaults after it was turned off, because the game forgets settings of mods it isn't loading. The app now saves them when a mod is turned off, including by switching skins or profiles, and puts them back when it's turned on.
- **Downloads that get cut off now resume on their own.** GameBanana sometimes drops a download part way, which used to fail with "error decoding response body" until you clicked Retry. The app now picks up where it stopped (or starts that file over if the server can't resume) and tries up to 5 times, showing "Connection dropped. Resuming…" under the progress bar. A download that stalls for a minute counts as dropped too. If it still can't finish, the error says how much arrived and that GameBanana may be busy.
- **No more false "ZZMI isn't installed" warning.** My Mods listed mods as missing a library called ZZMI even though it was there. Libraries that come with ZZMI are now recognized, and ones that really are missing, like RabbitFX, still get a warning.
- **The in-game overlay shows every mod's hotkeys.** With many mods, the overlay cut off whole mods past the fourth column. It now adds columns and shrinks the text until everything fits on screen.
- Hotkey labels no longer show commented-out lines from a mod's .ini (like `$muscles = 0,0,0` or `,3,3`). Those keys now list the settings they change instead.

## v0.3.0

### New
- **One skin per agent.** Turning on an outfit turns off that agent's other outfits, so two skins never fight. Add-ons like physics, censor or effect mods stay on. To keep any mod on next to others, pick "Allow with other skins" in its menu. You can switch this off in Settings.
- **Missing library warnings.** My Mods tells you when a mod needs a shared library such as RabbitFX that isn't installed or is turned off, or when a library is loaded twice, with a link to find it on GameBanana.
- **Store date filter.** Show only mods uploaded or updated in the last week, month, 3 months, or a date range you pick. Works with every sort, so you can see the most liked mods of the past month.
- **After a game update.** The app notices when Zenless Zone Zero updates and marks mods installed before it with "Check after update". My Mods walks you through it: back up Mods, check GameBanana for updated versions, and open ZZZ Mod Fixer if you set it in Settings. Click a mod's badge once it works, or "All my mods work".
- **Reload in game automatically** (Settings, off by default). While the game runs, changing mods presses F10 in the game for you.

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
