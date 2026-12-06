import { openUrl } from "@tauri-apps/plugin-opener";
import clsx from "clsx";
import { AlertTriangle, CheckCircle2, CircleDashed, Download, FolderOpen, Keyboard, Library, Store, XCircle } from "lucide-react";
import type { ReactNode } from "react";
import { useState } from "react";
import { ModDetails } from "../components/ModDetails";
import { ModRow } from "../components/ModRow";
import { QuickInstall } from "../components/QuickInstall";
import { Button, PageHeader } from "../components/ui";
import type { LibraryView, Settings, ZzmiStatus } from "../lib/api";
import { api, formatBytes } from "../lib/api";
import type { ModSummary } from "../lib/sources";
import { errText, useUi } from "../lib/store";
import { useInstalled } from "../lib/useInstalled";

function Row({ ok, warn, title, children, action }: { ok: boolean; warn?: boolean; title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-start gap-3 border-b border-line px-4 py-3 last:border-0">
      <div className={clsx("mt-0.5", ok ? "text-ok" : warn ? "text-accent" : "text-danger")}>
        {ok ? <CheckCircle2 size={18} /> : warn ? <CircleDashed size={18} /> : <XCircle size={18} />}
      </div>
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium">{title}</div>
        <div className="mt-0.5 text-xs text-muted">{children}</div>
      </div>
      {action}
    </div>
  );
}

function Stat({ icon, label, value, onClick }: { icon: ReactNode; label: string; value: ReactNode; onClick?: () => void }) {
  return (
    <button onClick={onClick} className="flex items-center gap-3 rounded-lg border border-line bg-panel p-4 text-left hover:border-muted">
      <div className="rounded-md bg-panel-2 p-2 text-accent">{icon}</div>
      <div>
        <div className="text-xl font-semibold">{value}</div>
        <div className="text-xs text-muted">{label}</div>
      </div>
    </button>
  );
}

export function DashboardPage({ status, library, settings }: { status?: ZzmiStatus; library?: LibraryView; settings?: Settings }) {
  const { setPage, toast, downloads } = useUi();
  const source = "gamebanana" as const;
  const installed = useInstalled(library);
  const [detail, setDetail] = useState<ModSummary | null>(null);
  const [quick, setQuick] = useState<ModSummary | null>(null);
  const blurAdult = settings?.blurAdult !== false;
  const rowProps = {
    source,
    showAdult: !!settings?.showAdult,
    blurAdult,
    installed: installed.mods,
    onOpen: setDetail,
    onDownload: setQuick,
    onMore: () => setPage("store"),
  };
  const mods = library?.library.mods ?? [];
  const enabled = mods.filter((m) => m.enabled);
  const active = Object.values(downloads).filter((d) => ["queued", "downloading", "extracting"].includes(d.status)).length;
  const open = (w: "mods" | "zzmi") => api.openPath(w).catch((e) => toast(errText(e), "error"));

  return (
    <div className="flex h-full flex-col">
      <PageHeader title="Dashboard" subtitle={status?.zzmiPath ?? "ZZMI not found yet"} />
      <div className="flex-1 space-y-6 overflow-auto p-6">
        <div className="grid grid-cols-4 gap-4">
          <Stat icon={<Library size={18} />} label="Installed mods" value={mods.length} onClick={() => setPage("library")} />
          <Stat icon={<CheckCircle2 size={18} />} label="Enabled" value={enabled.length} onClick={() => setPage("library")} />
          <Stat icon={<Download size={18} />} label="Downloading" value={active} onClick={() => setPage("downloads")} />
          <Stat icon={<FolderOpen size={18} />} label="Enabled size" value={formatBytes(enabled.reduce((a, m) => a + m.size, 0))} />
        </div>

        <ModRow title="Recently updated" params={{ sort: "updated" }} {...rowProps} />
        <ModRow title="Most liked" params={{ sort: "likes" }} {...rowProps} />

        <section>
          <h2 className="mb-2 text-sm font-semibold text-muted">ZZMI setup</h2>
          <div className="overflow-hidden rounded-lg border border-line bg-panel">
            <Row
              ok={!!status?.valid}
              title="ZZMI folder"
              action={
                status?.valid ? (
                  <Button variant="ghost" onClick={() => open("mods")} title="Open the Mods folder">
                    <FolderOpen size={14} />
                  </Button>
                ) : (
                  <Button onClick={() => setPage("settings")}>Set folder</Button>
                )
              }
            >
              {status?.valid ? status.zzmiPath : "Not set or not a ZZMI folder. Pick it in Settings (it holds d3dx.ini and Mods)."}
            </Row>
            <Row
              ok={!!status?.launcher}
              warn={!status?.launcher}
              title="XXMI Launcher"
              action={
                !status?.launcher && (
                  <Button variant="ghost" onClick={() => openUrl("https://github.com/SpectrumQT/XXMI-Launcher/releases")} title="Get the XXMI Launcher">
                    <Store size={14} />
                  </Button>
                )
              }
            >
              {status?.launcher
                ? "Found. Launch Modded starts the game through it."
                : "Not found next to the ZZMI folder. Mods still work; start the game from the XXMI Launcher yourself."}
            </Row>
            {status?.valid && !status.excludesDisabled && (
              <Row ok={false} title="d3dx.ini doesn't skip DISABLED folders">
                Turning mods off renames their folder to DISABLED_…, which ZZMI only ignores with “exclude_recursive = DISABLED*” in d3dx.ini. Updating ZZMI through the
                XXMI Launcher restores it.
              </Row>
            )}
          </div>
        </section>

        <section className="flex items-start gap-3 rounded-lg border border-line bg-panel p-4 text-sm text-muted">
          <Keyboard size={18} className="mt-0.5 shrink-0 text-accent" />
          <div>
            Changed mods while the game is running? Press <span className="text-fg">F10</span> in game to reload them. Each mod's hotkeys are under its menu in{" "}
            <button className="text-accent underline" onClick={() => setPage("library")}>
              My Mods
            </button>
            .
          </div>
        </section>

        <section className="flex items-start gap-3 rounded-lg border border-line bg-panel p-4 text-sm text-muted">
          <AlertTriangle size={18} className="mt-0.5 shrink-0 text-accent" />
          <div>
            Mods are client-side only and HoYoverse doesn't support them. Cosmetic mods through XXMI are widely used, but use them at your own risk. Use{" "}
            <span className="text-fg">Launch Vanilla</span> to turn every mod off for a clean session.
          </div>
        </section>
      </div>
      <QuickInstall mod={quick} installed={installed.files} onClose={() => setQuick(null)} />
      <ModDetails mod={detail} onClose={() => setDetail(null)} installedFileIds={installed.files} blurAdult={blurAdult} />
    </div>
  );
}
