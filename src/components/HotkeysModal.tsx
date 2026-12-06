import { useQuery } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import clsx from "clsx";
import { FileText, Globe, Keyboard } from "lucide-react";
import type { MouseEvent, ReactNode } from "react";
import { useEffect, useState } from "react";
import type { InstalledMod, KeyBind } from "../lib/api";
import { api } from "../lib/api";
import { providers } from "../lib/sources";
import { errText } from "../lib/store";
import { Button, Modal, Spinner } from "./ui";

/** "no_ctrl no_shift alt VK_9" -> "Alt + 9" */
function prettyKey(raw: string): string {
  return raw
    .split(/\s+or\s+/)
    .map((combo) =>
      combo
        .split(/\s+/)
        .filter((t) => t && !/^no_/i.test(t))
        .map((t) => {
          const k = t.replace(/^VK_/i, "");
          const lower = k.toLowerCase();
          const names: Record<string, string> = { ctrl: "Ctrl", shift: "Shift", alt: "Alt", up: "↑", down: "↓", left: "←", right: "→", oem_2: "/", divide: "Num /", multiply: "Num *", subtract: "Num -", add: "Num +" };
          if (names[lower]) return names[lower];
          if (/^numpad\d$/i.test(k)) return `Num ${k.slice(-1)}`;
          return k.length === 1 ? k.toUpperCase() : k.replace(/_/g, " ");
        })
        .join(" + "),
    )
    .filter(Boolean)
    .join("  or  ");
}

const kindLabel: Record<string, string> = { cycle: "cycles", toggle: "toggles", hold: "hold", activate: "press" };

/** What a key does, best guess: the author's comment, else the variable names. */
function describe(k: KeyBind): string {
  if (k.comment) return k.comment;
  const vars = k.vars.map((v) => {
    const [name, values] = v.split("=").map((x) => x.trim());
    const n = values?.split(",").length ?? 0;
    return `${name.replace(/^\$/, "")}${n > 1 ? ` (${n} states)` : ""}`;
  });
  return vars.join(", ") || k.section.replace(/^Key/i, "");
}

type Tab = "keys" | "notes" | "page";

/** A mod's hotkeys (read from its .ini files), its readme files, and the
 * description from its GameBanana page, where authors often list keys too. */
export function HotkeysModal({ mod, onClose }: { mod: InstalledMod | null; onClose: () => void }) {
  const help = useQuery({ queryKey: ["help", mod?.id, mod?.diskName], queryFn: () => api.modHelp(mod!.id), enabled: !!mod });
  const page = useQuery({
    queryKey: ["details", mod?.source?.provider, mod?.source?.modId],
    queryFn: () => providers.gamebanana.details(mod!.source!.modId),
    enabled: !!mod?.source,
  });
  const [tab, setTab] = useState<Tab>("keys");
  useEffect(() => setTab("keys"), [mod?.id]);
  if (!mod) return null;

  const keys = help.data?.keys ?? [];
  const notes = help.data?.notes ?? [];
  const tabs: { id: Tab; label: string; icon: ReactNode; show: boolean }[] = [
    { id: "keys", label: `Hotkeys${help.data ? ` (${keys.length})` : ""}`, icon: <Keyboard size={14} />, show: true },
    { id: "notes", label: `Readme${notes.length ? ` (${notes.length})` : ""}`, icon: <FileText size={14} />, show: notes.length > 0 },
    { id: "page", label: "GameBanana page", icon: <Globe size={14} />, show: !!mod.source },
  ];
  const onDescClick = (e: MouseEvent) => {
    const a = (e.target as HTMLElement).closest("a");
    if (a) {
      e.preventDefault();
      const href = a.getAttribute("href");
      if (href && /^https?:/.test(href)) openUrl(href);
    }
  };

  // Group keys by .ini file when a mod has several.
  const files = [...new Set(keys.map((k) => k.file))];

  return (
    <Modal open onClose={onClose} wide>
      <div className="flex max-h-[85vh] flex-col">
        <div className="border-b border-line px-5 pt-5">
          <h2 className="text-lg font-semibold">{mod.name}</h2>
          <p className="mt-0.5 text-xs text-muted">Keys work in game while the agent is on screen. Press F10 after changing mods to reload them.</p>
          <div className="mt-3 flex gap-1">
            {tabs
              .filter((t) => t.show)
              .map((t) => (
                <button
                  key={t.id}
                  onClick={() => setTab(t.id)}
                  className={clsx("flex items-center gap-1.5 border-b-2 px-3 py-2 text-sm", tab === t.id ? "border-accent text-fg" : "border-transparent text-muted hover:text-fg")}
                >
                  {t.icon} {t.label}
                </button>
              ))}
          </div>
        </div>
        <div className="selectable min-h-0 flex-1 overflow-auto p-5 text-sm">
          {tab === "keys" && (
            <>
              {help.isLoading && <Spinner />}
              {help.error && <div className="text-danger">{errText(help.error)}</div>}
              {help.data && !keys.length && (
                <div className="text-muted">
                  This mod's .ini files don't define any hotkeys.
                  {mod.source ? " Check the GameBanana page tab in case the author lists keys there." : ""}
                </div>
              )}
              {files.map((f) => (
                <div key={f} className="mb-4">
                  {files.length > 1 && <div className="mb-1.5 text-xs font-semibold text-muted">{f}</div>}
                  <div className="overflow-hidden rounded-lg border border-line">
                    {keys
                      .filter((k) => k.file === f)
                      .map((k, i) => (
                        <div key={i} className="flex items-start gap-4 border-b border-line bg-panel px-3 py-2 last:border-0">
                          <div className="w-44 shrink-0">
                            <kbd className="rounded border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-xs text-fg">{prettyKey(k.key)}</kbd>
                            {k.back && (
                              <div className="mt-1 text-[11px] text-muted">
                                back: <kbd className="font-mono">{prettyKey(k.back)}</kbd>
                              </div>
                            )}
                          </div>
                          <div className="min-w-0 flex-1">
                            <div className="whitespace-pre-line">{describe(k)}</div>
                            <div className="mt-0.5 text-xs text-muted">
                              {[kindLabel[k.kind] ?? k.kind, k.comment && k.vars.join(", ")].filter(Boolean).join(" · ")}
                            </div>
                          </div>
                        </div>
                      ))}
                  </div>
                </div>
              ))}
            </>
          )}
          {tab === "notes" &&
            notes.map((n) => (
              <div key={n.file} className="mb-4">
                <div className="mb-1.5 text-xs font-semibold text-muted">{n.file}</div>
                <pre className="rounded-lg border border-line bg-panel-2 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap">{n.text}</pre>
              </div>
            ))}
          {tab === "page" && (
            <div className="mod-description" onClick={onDescClick}>
              {page.isLoading && <Spinner />}
              {page.error && <div className="text-danger">{errText(page.error)}</div>}
              {page.data && <div dangerouslySetInnerHTML={{ __html: page.data.descriptionHtml || "<p>No description.</p>" }} />}
            </div>
          )}
        </div>
        <div className="flex justify-end border-t border-line px-5 py-3">
          <Button onClick={onClose}>Close</Button>
        </div>
      </div>
    </Modal>
  );
}
