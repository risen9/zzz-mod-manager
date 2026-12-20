import { useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { FileDown } from "lucide-react";
import { useEffect, useState } from "react";
import { ChoiceModal } from "./components/ChoiceModal";
import { WhatsNew } from "./components/PatchNotes";
import { Sidebar } from "./components/Sidebar";
import { Toasts } from "./components/Toasts";
import type { DownloadEvent } from "./lib/api";
import { api } from "./lib/api";
import { installLocalFile, onDownloadEvent } from "./lib/install";
import { applyAccent, usePrefs } from "./lib/prefs";
import { errText, useUi } from "./lib/store";
import { DashboardPage } from "./pages/Dashboard";
import { DownloadsPage } from "./pages/Downloads";
import { LibraryPage } from "./pages/Library";
import { SettingsPage } from "./pages/Settings";
import { StorePage } from "./pages/Store";

export default function App() {
  const qc = useQueryClient();
  const { page, toast } = useUi();
  const [choice, setChoice] = useState<DownloadEvent | null>(null);
  const [dragging, setDragging] = useState(false);
  const accent = usePrefs((s) => s.accent);
  useEffect(() => applyAccent(accent), [accent]);

  // Drop archives or paks anywhere on the window to install them.
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent(async (e) => {
      const p = e.payload;
      if (p.type === "enter") setDragging(p.paths.length > 0);
      else if (p.type === "leave") setDragging(false);
      else if (p.type === "drop") {
        setDragging(false);
        // Archives, or mod folders dragged straight from Explorer.
        for (const f of p.paths) await installLocalFile(f, setChoice);
        qc.invalidateQueries({ queryKey: ["library"] });
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const settings = useQuery({ queryKey: ["settings"], queryFn: api.getSettings });
  const status = useQuery({ queryKey: ["status"], queryFn: api.zzmiStatus });
  const library = useQuery({ queryKey: ["library"], queryFn: api.getLibrary });

  // First run: find ZZMI automatically.
  useEffect(() => {
    if (settings.data && !settings.data.zzmiPath) {
      api.detectZzmi().then((p) => {
        if (p) {
          qc.invalidateQueries();
          toast(`Found ZZMI at ${p}`, "ok");
        }
      });
    }
  }, [settings.data?.zzmiPath]); // eslint-disable-line react-hooks/exhaustive-deps

  // Pick up folders added or toggled outside the app when the window gets focus.
  useEffect(() => {
    const onFocus = () => qc.invalidateQueries({ queryKey: ["library"] });
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [qc]);

  useEffect(() => {
    const unsubs = [
      listen<DownloadEvent>("download", (e) => {
        onDownloadEvent(e.payload);
        if (e.payload.status === "installed") toast(`Installed ${e.payload.name}`, "ok");
        if (e.payload.status === "choose") setChoice(e.payload);
        if (e.payload.status === "error") toast(`${e.payload.name}: ${e.payload.error}`, "error");
      }),
      listen("library-changed", () => qc.invalidateQueries({ queryKey: ["library"] })),
    ];
    return () => unsubs.forEach((u) => u.then((f) => f()));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const launch = async (vanilla: boolean) => {
    try {
      await api.launchGame(vanilla);
      qc.invalidateQueries({ queryKey: ["library"] });
      toast(vanilla ? "All mods off. Starting Zenless Zone Zero through XXMI…" : "Mods applied. Starting Zenless Zone Zero through XXMI…", "ok");
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      qc.invalidateQueries({ queryKey: ["library"] });
    }
  };

  return (
    <div className="flex h-full">
      <Sidebar onLaunch={launch} vanillaMode={!!library.data?.library.vanillaMode} />
      <main className="min-w-0 flex-1">
        {page === "dashboard" && <DashboardPage status={status.data} library={library.data} settings={settings.data} />}
        {page === "store" && <StorePage settings={settings.data} library={library.data} />}
        {page === "library" && <LibraryPage view={library.data} onChoose={setChoice} />}
        {page === "downloads" && <DownloadsPage onChoose={setChoice} />}
        {page === "settings" && <SettingsPage settings={settings.data} />}
      </main>
      {dragging && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-bg/80 backdrop-blur-sm">
          <div className="flex flex-col items-center gap-3 rounded-2xl border-2 border-dashed border-accent px-16 py-12 text-center">
            <FileDown size={44} className="text-accent" />
            <div className="text-lg font-semibold">Drop to install</div>
            <div className="text-sm text-muted">.zip, .7z, .rar or a mod folder</div>
          </div>
        </div>
      )}
      <ChoiceModal download={choice} onDone={() => setChoice(null)} />
      <WhatsNew />
      <Toasts />
    </div>
  );
}
