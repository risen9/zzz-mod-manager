import { useQuery, useQueryClient } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import clsx from "clsx";
import { Archive, ArchiveRestore, Check, Keyboard, Search, Trash2 } from "lucide-react";
import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { AllNotesModal } from "../components/PatchNotes";
import { Button, PageHeader, Toggle } from "../components/ui";
import type { Settings } from "../lib/api";
import { api, formatBytes } from "../lib/api";
import { hotkeyFromEvent, prettyHotkey } from "../lib/keys";
import { ACCENTS, usePrefs } from "../lib/prefs";
import { errText, useUi } from "../lib/store";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-lg border border-line bg-panel">
      <div className="border-b border-line px-4 py-3 text-sm font-semibold">{title}</div>
      <div className="space-y-4 p-4">{children}</div>
    </section>
  );
}

const DEFAULT_HOTKEY = "Ctrl+Shift+KeyH";

/** Click, then press the new key combination. Esc cancels. */
function HotkeyPicker({ value, onChange }: { value: string; onChange: (hk: string) => void }) {
  const [recording, setRecording] = useState(false);
  const [hint, setHint] = useState("");
  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setRecording(false);
        setHint("");
        return;
      }
      const r = hotkeyFromEvent(e);
      if (r.error) setHint(r.error);
      if (r.hotkey) {
        setRecording(false);
        setHint("");
        onChange(r.hotkey);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [recording, onChange]);
  return (
    <div className="flex flex-col items-end gap-1">
      <Button onClick={() => setRecording((r) => !r)} className={recording ? "border-accent" : undefined}>
        <Keyboard size={14} /> {recording ? "Press a key combination…" : prettyHotkey(value || DEFAULT_HOTKEY)}
      </Button>
      {hint && <div className="max-w-72 text-right text-xs text-accent">{hint}</div>}
    </div>
  );
}

export function SettingsPage({ settings }: { settings?: Settings }) {
  const qc = useQueryClient();
  const { toast } = useUi();
  const { accent, setAccent, sidebarCollapsed, setSidebarCollapsed } = usePrefs();
  const waiting = useUi((s) => Object.values(s.downloads).some((d) => ["queued", "downloading", "extracting", "choose"].includes(d.status)));
  const [storageBusy, setStorageBusy] = useState(false);
  const [showNotes, setShowNotes] = useState(false);
  const storage = async (fn: () => Promise<void>) => {
    setStorageBusy(true);
    try {
      await fn();
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      setStorageBusy(false);
    }
  };
  const backup = () =>
    storage(async () => {
      const stamp = new Date().toISOString().slice(0, 10);
      const dest = await saveDialog({ title: "Save a backup of ZZMI\\Mods", defaultPath: `zzz-mods-backup-${stamp}.zip`, filters: [{ name: "Zip", extensions: ["zip"] }] });
      if (!dest) return;
      const n = await api.backupMods(dest);
      toast(`Backed up ${n} files from Mods`, "ok");
    });
  const restore = () =>
    storage(async () => {
      const src = await openDialog({ title: "Pick a Mods backup", filters: [{ name: "Zip", extensions: ["zip"] }] });
      if (!src) return;
      const r = await api.restoreMods(src as string);
      toast(`Restored ${r.restored} mod folder${r.restored === 1 ? "" : "s"}${r.skipped ? `, skipped ${r.skipped} already in Mods` : ""}.`, "ok");
      refresh();
    });
  const version = useQuery({ queryKey: ["version"], queryFn: getVersion });
  const patch = useQuery({ queryKey: ["gamePatch"], queryFn: api.gamePatchStatus, retry: false });
  const pickGame = async () => {
    const dir = (await openDialog({ directory: true, title: "Select the folder with ZenlessZoneZero.exe" })) as string | null;
    if (!dir) return;
    await save({ gameFolder: dir });
    qc.invalidateQueries({ queryKey: ["gamePatch"] });
  };
  const refresh = () => {
    qc.invalidateQueries({ queryKey: ["settings"] });
    qc.invalidateQueries({ queryKey: ["status"] });
    qc.invalidateQueries({ queryKey: ["library"] });
  };

  const save = async (patch: Partial<Settings>) => {
    if (!settings) return;
    try {
      await api.updateSettings({ ...settings, ...patch });
      refresh();
    } catch (e) {
      toast(errText(e), "error");
    }
  };

  const pickFolder = async () => {
    let dir = (await openDialog({ directory: true, title: "Select your ZZMI folder (the one with d3dx.ini and Mods)" })) as string | null;
    if (!dir) return;
    // Picking the Mods folder itself is an easy slip: use its parent.
    if (/[\\/]mods[\\/]?$/i.test(dir)) dir = dir.replace(/[\\/]mods[\\/]?$/i, "");
    save({ zzmiPath: dir });
  };

  const detect = async () => {
    const found = await api.detectZzmi();
    if (found) {
      await save({ zzmiPath: found });
      toast(`Found ZZMI at ${found}`, "ok");
    } else toast("Couldn't find ZZMI automatically. Pick the folder by hand.", "error");
  };

  return (
    <div className="flex h-full flex-col">
      <PageHeader title="Settings" />
      <div className="max-w-3xl flex-1 space-y-5 overflow-auto p-6">
        <Section title="ZZMI">
          <div>
            <div className="mb-1 text-sm">ZZMI folder</div>
            <div className="flex gap-2">
              <input readOnly value={settings?.zzmiPath ?? ""} placeholder="Not set" className="flex-1 rounded-md border border-line bg-panel-2 px-3 py-2 text-sm" />
              <Button onClick={detect}>
                <Search size={14} /> Detect
              </Button>
              <Button onClick={pickFolder}>Browse…</Button>
            </div>
            <div className="mt-1 text-xs text-muted">
              The folder that holds d3dx.ini and Mods. With the XXMI Launcher it's usually %APPDATA%\XXMI Launcher\ZZMI.
            </div>
          </div>
          <div>
            <div className="mb-1 text-sm">Game folder</div>
            <div className="flex gap-2">
              <input readOnly value={patch.data?.gameFolder ?? ""} placeholder="Not found" className="flex-1 rounded-md border border-line bg-panel-2 px-3 py-2 text-sm" />
              <Button onClick={pickGame}>Browse…</Button>
            </div>
            <div className="mt-1 text-xs text-muted">
              The folder with ZenlessZoneZero.exe, normally found through the XXMI Launcher.
              {patch.data?.version ? ` Game version: ${patch.data.version}.` : ""} The app uses it to notice game updates, which often break mods.
            </div>
          </div>
          <div>
            <div className="mb-1 text-sm">ZZZ Mod Fixer</div>
            <div className="flex gap-2">
              <input readOnly value={settings?.fixerPath ?? ""} placeholder="Not set" className="flex-1 rounded-md border border-line bg-panel-2 px-3 py-2 text-sm" />
              <Button
                onClick={async () => {
                  const exe = (await openDialog({ title: "Select ZZZ Mod Fixer's .exe", filters: [{ name: "Program", extensions: ["exe"] }] })) as string | null;
                  if (exe) save({ fixerPath: exe });
                }}
              >
                Browse…
              </Button>
            </div>
            <div className="mt-1 text-xs text-muted">After a game update, My Mods can open it in your Mods folder. Get it from GameBanana (tool 23064) or its GitHub page.</div>
          </div>
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Enable mods right after installing</div>
              <div className="text-xs text-muted">Turn off to install mods switched off (as DISABLED_ folders) and turn them on in My Mods.</div>
            </div>
            <Toggle checked={!!settings?.autoEnable} onChange={(v) => save({ autoEnable: v })} />
          </label>
        </Section>

        <Section title="Agents">
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">One skin per agent</div>
              <div className="text-xs text-muted">
                Turning on an outfit turns off that agent's other outfits. Add-ons such as physics, censor or effect mods stay on. To keep any mod on with others, use "Allow with other skins" in its menu.
              </div>
            </div>
            <Toggle checked={settings?.onePerAgent !== false} onChange={(v) => save({ onePerAgent: v })} />
          </label>
        </Section>

        <Section title="Reload in game">
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Reload mods in game automatically</div>
              <div className="text-xs text-muted">
                While the game runs, turning mods on or off, switching profiles or installing presses F10 in the game for you. The game comes to the front for a moment to take the key. Off by default, since a few antivirus tools dislike apps that send keys to other programs.
              </div>
            </div>
            <Toggle checked={!!settings?.autoReload} onChange={(v) => save({ autoReload: v })} />
          </label>
          <div className="flex items-center justify-between gap-4">
            <div className="text-xs text-muted">Try it: reloads mods in the running game now.</div>
            <Button
              onClick={() =>
                api
                  .reloadGame()
                  .then((ok) => toast(ok ? "Sent F10 to the game" : "The game isn't running", ok ? "ok" : "info"))
                  .catch((e) => toast(errText(e), "error"))
              }
            >
              Reload now
            </Button>
          </div>
        </Section>

        <Section title="In-game overlay">
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Hotkey overlay</div>
              <div className="text-xs text-muted">
                Press the overlay key in game to see the hotkeys of every enabled mod on top of the game. Keep this app open (minimized is fine) while you play.
                If it doesn't show over the game, set the game's display mode to windowed or borderless.
              </div>
            </div>
            <Toggle checked={settings?.overlayEnabled !== false} onChange={(v) => save({ overlayEnabled: v })} />
          </label>
          <div className={clsx("flex items-center justify-between gap-4", settings?.overlayEnabled === false && "opacity-50")}>
            <div>
              <div className="text-sm">Show and hide with</div>
              <div className="text-xs text-muted">Works anywhere while the app runs. Pick keys your mods and the game don't use.</div>
            </div>
            <HotkeyPicker value={settings?.overlayHotkey ?? ""} onChange={(hk) => save({ overlayHotkey: hk })} />
          </div>
          <div className="flex items-center justify-between gap-4">
            <div className="text-sm">Screen side</div>
            <div className="flex overflow-hidden rounded-md border border-line">
              {(["left", "right"] as const).map((side) => (
                <button
                  key={side}
                  onClick={() => save({ overlaySide: side })}
                  className={clsx("px-3 py-1.5 text-sm capitalize", (settings?.overlaySide === "left" ? "left" : "right") === side ? "bg-accent text-accent-fg" : "text-muted hover:text-fg")}
                >
                  {side}
                </button>
              ))}
            </div>
          </div>
          <div className="flex items-center justify-between gap-4">
            <div className="text-sm">Background opacity</div>
            <input
              type="range"
              min={30}
              max={100}
              step={5}
              className="w-48 accent-[var(--color-accent)]"
              value={Math.round((settings?.overlayOpacity || 0.85) * 100)}
              onChange={(e) => save({ overlayOpacity: Number(e.target.value) / 100 })}
            />
          </div>
          <div className="flex items-center justify-between gap-4">
            <div className="text-xs text-muted">Opens the overlay on this screen. Press the button or the overlay key again to close it.</div>
            <Button disabled={settings?.overlayEnabled === false} onClick={() => api.toggleOverlay().catch((e) => toast(errText(e), "error"))}>
              Preview overlay
            </Button>
          </div>
        </Section>

        <Section title="Store">
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Show adult content</div>
              <div className="text-xs text-muted">Off by default.</div>
            </div>
            <Toggle checked={!!settings?.showAdult} onChange={(v) => save({ showAdult: v })} />
          </label>
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className={settings?.showAdult ? "text-sm" : "text-sm text-muted"}>Blur adult thumbnails</div>
              <div className="text-xs text-muted">Turn off to show adult mod images unblurred. Only applies when adult content is shown.</div>
            </div>
            <Toggle checked={settings?.blurAdult !== false} disabled={!settings?.showAdult} onChange={(v) => save({ blurAdult: v })} />
          </label>
        </Section>

        <Section title="Appearance">
          <div>
            <div className="mb-2 text-sm">Accent color</div>
            <div className="flex flex-wrap gap-2">
              {ACCENTS.map((a) => (
                <button
                  key={a.id}
                  title={a.name}
                  onClick={() => setAccent(a.id)}
                  className={clsx("flex h-8 w-8 items-center justify-center rounded-full border-2", accent === a.id ? "border-fg" : "border-transparent")}
                  style={{ background: a.color, color: a.fg }}
                >
                  {accent === a.id && <Check size={15} />}
                </button>
              ))}
            </div>
          </div>
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Compact sidebar</div>
              <div className="text-xs text-muted">Show icons only, for more room in the store.</div>
            </div>
            <Toggle checked={sidebarCollapsed} onChange={setSidebarCollapsed} />
          </label>
        </Section>

        <Section title="Storage">
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Back up Mods</div>
              <div className="text-xs text-muted">
                Saves the whole ZZMI\Mods folder to a zip. Restoring puts back mod folders that are missing and never overwrites one you have.
              </div>
            </div>
            <div className="flex shrink-0 gap-2">
              <Button onClick={backup} disabled={storageBusy}>
                <Archive size={14} /> Back up
              </Button>
              <Button onClick={restore} disabled={storageBusy}>
                <ArchiveRestore size={14} /> Restore
              </Button>
            </div>
          </div>
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Clear download cache</div>
              <div className="text-xs text-muted">Deletes leftover downloads and unpacked archives. Installed mods aren't touched.</div>
            </div>
            <Button
              disabled={storageBusy || waiting}
              title={waiting ? "Wait for downloads to finish first" : undefined}
              onClick={() =>
                storage(async () => {
                  const freed = await api.clearDownloadCache();
                  toast(freed ? `Freed ${formatBytes(freed)}` : "The cache was already empty", "ok");
                })
              }
            >
              <Trash2 size={14} /> Clear cache
            </Button>
          </div>
        </Section>

        <Section title="About">
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">ZZZ Mod Manager {version.data && `v${version.data}`}</div>
              <div className="text-xs text-muted">The app checks for updates when it starts and shows a button in the sidebar when one is ready.</div>
            </div>
            <div className="flex shrink-0 gap-2">
              <Button onClick={() => setShowNotes(true)}>Patch notes</Button>
              <Button onClick={() => window.dispatchEvent(new Event("check-for-updates"))}>Check for updates</Button>
            </div>
          </div>
        </Section>

        {showNotes && <AllNotesModal onClose={() => setShowNotes(false)} />}
        <div className="text-xs text-muted">ZZZ Mod Manager is a fan-made tool, not affiliated with HoYoverse, XXMI or GameBanana.</div>
      </div>
    </div>
  );
}
