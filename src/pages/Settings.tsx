import { useQuery, useQueryClient } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import clsx from "clsx";
import { Archive, ArchiveRestore, Check, Search, Trash2 } from "lucide-react";
import type { ReactNode } from "react";
import { useState } from "react";
import { Button, PageHeader, Toggle } from "../components/ui";
import type { Settings } from "../lib/api";
import { api, formatBytes } from "../lib/api";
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

export function SettingsPage({ settings }: { settings?: Settings }) {
  const qc = useQueryClient();
  const { toast } = useUi();
  const { accent, setAccent, sidebarCollapsed, setSidebarCollapsed } = usePrefs();
  const waiting = useUi((s) => Object.values(s.downloads).some((d) => ["queued", "downloading", "extracting", "choose"].includes(d.status)));
  const [storageBusy, setStorageBusy] = useState(false);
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
          <label className="flex items-center justify-between gap-4">
            <div>
              <div className="text-sm">Enable mods right after installing</div>
              <div className="text-xs text-muted">Turn off to install mods switched off (as DISABLED_ folders) and turn them on in My Mods.</div>
            </div>
            <Toggle checked={!!settings?.autoEnable} onChange={(v) => save({ autoEnable: v })} />
          </label>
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
            <Button onClick={() => window.dispatchEvent(new Event("check-for-updates"))}>Check for updates</Button>
          </div>
        </Section>

        <div className="text-xs text-muted">ZZZ Mod Manager is a fan-made tool, not affiliated with HoYoverse, XXMI or GameBanana.</div>
      </div>
    </div>
  );
}
