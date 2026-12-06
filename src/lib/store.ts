import { create } from "zustand";
import type { DownloadEvent } from "./api";

export type Page = "dashboard" | "store" | "library" | "downloads" | "settings";

export interface Toast {
  id: number;
  kind: "info" | "error" | "ok";
  text: string;
}

interface UiState {
  page: Page;
  setPage: (p: Page) => void;
  downloads: Record<string, DownloadEvent>;
  upsertDownload: (d: DownloadEvent) => void;
  removeDownload: (id: string) => void;
  clearFinished: () => void;
  toasts: Toast[];
  toast: (text: string, kind?: Toast["kind"]) => void;
  dismissToast: (id: number) => void;
}

let toastId = 0;

export const useUi = create<UiState>((set) => ({
  page: "dashboard",
  setPage: (page) => set({ page }),
  downloads: {},
  upsertDownload: (d) => set((s) => ({ downloads: { ...s.downloads, [d.id]: d } })),
  removeDownload: (id) =>
    set((s) => {
      const next = { ...s.downloads };
      delete next[id];
      return { downloads: next };
    }),
  clearFinished: () =>
    set((s) => ({
      downloads: Object.fromEntries(Object.entries(s.downloads).filter(([, d]) => !["installed", "error"].includes(d.status))),
    })),
  toasts: [],
  toast: (text, kind = "info") => {
    const id = ++toastId;
    set((s) => ({ toasts: [...s.toasts, { id, kind, text }] }));
    setTimeout(() => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })), kind === "error" ? 8000 : 4500);
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

export const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
