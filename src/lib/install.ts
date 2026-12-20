// Shared install flows used by the store cards, mod details, My Mods,
// share codes and the Downloads page.
import { api } from "./api";
import type { DownloadEvent, InstallMeta, InstalledMod, ProviderId } from "./api";
import type { ModDetail, ModFile } from "./sources";
import { providers } from "./sources";
import { errText, useUi } from "./store";

const fileKey = (p: string, modId: number, fileId: number) => `${p}:${modId}:${fileId}`;
/** Updates: once the new file is installed, the old copy is removed. */
const replaceAfter = new Map<string, string>();

/** Install one or more files of a mod. */
export async function installFiles(mod: ModDetail, files: ModFile[], opts: { replaces?: string } = {}) {
  const { toast } = useUi.getState();
  let queued = 0;
  for (const f of files) {
    try {
      if (opts.replaces) replaceAfter.set(fileKey(mod.source, mod.id, f.id), opts.replaces);
      await providers[mod.source].install(mod, f);
      queued++;
    } catch (e) {
      toast(errText(e), "error");
    }
  }
  if (queued) toast(`${queued > 1 ? `Downloading ${queued} files of ${mod.name}` : `Downloading ${mod.name}`}… Progress is in Downloads.`, "info");
  return { queued };
}

/** Call whenever a download event arrives from the backend. */
export function onDownloadEvent(d: DownloadEvent) {
  useUi.getState().upsertDownload(d);
  if (d.status === "installed") afterInstalled(d);
}

export function afterInstalled(d: Pick<DownloadEvent, "provider" | "modId" | "fileId">) {
  const k = fileKey(d.provider, d.modId, d.fileId);
  const old = replaceAfter.get(k);
  if (!old) return;
  replaceAfter.delete(k);
  // The new install may already have replaced it (same file); ignore that case.
  api.uninstallMod(old).catch(() => {});
}

/** Install the same file again after a failure. */
export async function retryDownload(d: DownloadEvent) {
  const { removeDownload, toast } = useUi.getState();
  try {
    const mod = await providers[d.provider].details(d.modId);
    const file = mod.files.find((f) => f.id === d.fileId);
    if (!file) throw new Error("That file is no longer on the mod's page.");
    removeDownload(d.id);
    await installFiles(mod, [file]);
  } catch (e) {
    toast(errText(e), "error");
  }
}

/** Install an archive or mod folder from disk (button or drag and drop). */
export async function installLocalFile(path: string, onChoose: (d: DownloadEvent) => void) {
  const { toast } = useUi.getState();
  const name = path.split(/[\\/]/).pop()!.replace(/\.(zip|7z|rar)$/i, "");
  try {
    const staged = await api.stageLocal(path);
    const meta: InstallMeta = { name, author: "", version: "", summary: "Installed from a file", category: "" };
    if (staged.scan.options.length === 1) {
      await api.finalizeInstall(staged.stagingId, [0], meta);
      toast(`Installed ${name}`, "ok");
    } else {
      onChoose({ id: staged.stagingId, provider: "gamebanana", modId: 0, fileId: 0, name, status: "choose", received: 0, total: 0, staged, meta });
    }
  } catch (e) {
    toast(`${name}: ${errText(e)}`, "error");
  }
}

export function modPageUrl(_provider: ProviderId, modId: number) {
  return `https://gamebanana.com/mods/${modId}`;
}

// ---------- profile share codes ----------

interface ShareData {
  v: 1;
  n: string;
  m: [string, number, number][];
}

const toB64 = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));
const fromB64 = (s: string) => new TextDecoder().decode(Uint8Array.from(atob(s), (c) => c.charCodeAt(0)));

export function encodeProfile(name: string, mods: InstalledMod[]) {
  const shareable = mods.filter((m) => m.source && m.source.modId);
  const data: ShareData = { v: 1, n: name, m: shareable.map((m) => ["g", m.source!.modId, m.source!.fileId]) };
  return { code: `zmm1:${toB64(JSON.stringify(data))}`, skipped: mods.length - shareable.length };
}

export function decodeProfile(code: string): { name: string; mods: { provider: ProviderId; modId: number; fileId: number }[] } {
  const body = code.trim().replace(/^zmm1:/, "");
  let data: ShareData;
  try {
    data = JSON.parse(fromB64(body));
  } catch {
    throw new Error("That doesn't look like a profile code. It should start with zmm1:");
  }
  if (data.v !== 1 || !Array.isArray(data.m)) throw new Error("This profile code is from a newer version of the app.");
  return {
    name: String(data.n || "Shared profile").slice(0, 60),
    mods: data.m
      .filter((x) => Array.isArray(x) && x[0] === "g" && Number.isInteger(x[1]) && Number.isInteger(x[2]))
      .map(([, modId, fileId]) => ({ provider: "gamebanana" as const, modId, fileId })),
  };
}

/** Create a profile from a share code: enable what's installed, download the rest. */
export async function importProfile(code: string, library: InstalledMod[]) {
  const { name, mods } = decodeProfile(code);
  const profile = await api.createProfile(name, false);
  await api.applyProfile(profile.id);
  let enabled = 0;
  const missing: typeof mods = [];
  const problems: string[] = [];
  for (const want of mods) {
    const have = library.find((m) => m.source?.provider === want.provider && m.source.modId === want.modId && m.source.fileId === want.fileId);
    if (have) {
      try {
        await api.setModEnabled(have.id, true);
        enabled++;
      } catch (e) {
        problems.push(`${have.name}: ${errText(e)}`);
      }
    } else missing.push(want);
  }
  let downloading = 0;
  for (const want of missing) {
    try {
      const mod = await providers[want.provider].details(want.modId);
      const file = mod.files.find((f) => f.id === want.fileId) ?? mod.files.find((f) => f.primary && !f.archived);
      if (!file) throw new Error("no downloadable file");
      await installFiles(mod, [file]);
      downloading++;
    } catch (e) {
      problems.push(`mod ${want.modId}: ${errText(e)}`);
    }
  }
  return { name, enabled, downloading, problems };
}
