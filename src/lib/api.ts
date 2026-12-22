// Typed wrappers around the Rust commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  zzmiPath?: string | null;
  showAdult: boolean;
  blurAdult: boolean;
  autoEnable: boolean;
  overlayEnabled: boolean;
  /** e.g. "Ctrl+Shift+KeyH"; empty means the default. */
  overlayHotkey: string;
  overlaySide: string;
  overlayOpacity: number;
  onePerAgent: boolean;
  autoReload: boolean;
  gameFolder?: string | null;
  fixerPath?: string | null;
}

export interface ModKeys {
  id: string;
  name: string;
  category: string;
  keys: KeyBind[];
}

export interface LibIssue {
  kind: "missing" | "duplicate";
  namespace: string;
  name: string;
  gamebananaId?: number | null;
  mods: string[];
}

export interface GamePatch {
  from: string;
  to: string;
  at: string;
  ok: string[];
  dismissed: boolean;
}

export interface PatchStatus {
  gameFolder?: string | null;
  version?: string | null;
  patch?: GamePatch | null;
  maybeBroken: string[];
}

export interface OverlayData {
  mods: ModKeys[];
  hotkey: string;
  side: "left" | "right";
  opacity: number;
}

export interface ZzmiStatus {
  zzmiPath?: string | null;
  valid: boolean;
  modsDirExists: boolean;
  d3dxIni: boolean;
  d3d11Dll: boolean;
  launcher?: string | null;
  excludesDisabled: boolean;
}

export type ProviderId = "gamebanana";

export interface ModSource {
  provider: ProviderId;
  modId: number;
  fileId: number;
  fileName: string;
  fileVersion: string;
}

export interface InstalledMod {
  id: string;
  name: string;
  author: string;
  version: string;
  summary: string;
  thumbnailUrl?: string | null;
  category: string;
  source?: ModSource | null;
  /** Folder in Mods without the DISABLED_ prefix. */
  folder: string;
  /** Folder name on disk right now. */
  diskName: string;
  enabled: boolean;
  size: number;
  installedAt: string;
  /** Already in Mods before (or outside) this app. */
  adopted: boolean;
  inis: string[];
  /** Absolute path of a preview image shipped in the folder. */
  preview?: string | null;
  /** Files it puts in ZZMI\ShaderFixes while enabled. */
  shaderFixes: number;
  /** Stays on next to the agent's other mods in one-skin-per-agent mode. */
  allowBoth: boolean;
}

export interface Profile {
  id: string;
  name: string;
  enabled: string[];
}

export interface Library {
  mods: InstalledMod[];
  profiles: Profile[];
  activeProfile: string;
  vanillaMode: boolean;
}

export interface Conflict {
  mods: string[];
  names: string[];
  shared: number;
}

export interface LibraryView {
  library: Library;
  conflicts: Conflict[];
}

export interface ModOption {
  label: string;
  inis: string[];
  shaderFixes: number;
  fileCount: number;
  size: number;
}

export interface Staged {
  stagingId: string;
  scan: { options: ModOption[]; ignored: string[] };
}

export interface KeyBind {
  file: string;
  section: string;
  key: string;
  back: string;
  kind: string;
  comment: string;
  vars: string[];
}

export interface ModHelp {
  keys: KeyBind[];
  notes: { file: string; text: string }[];
}

export interface InstallMeta {
  name: string;
  author: string;
  version: string;
  summary: string;
  thumbnailUrl?: string | null;
  category: string;
  source?: ModSource | null;
}

export interface DownloadEvent {
  id: string;
  provider: ProviderId;
  modId: number;
  fileId: number;
  name: string;
  /** The file (component or variant) being downloaded; empty for local installs. */
  fileName?: string;
  thumbnailUrl?: string | null;
  status: "queued" | "downloading" | "extracting" | "choose" | "installed" | "error";
  received: number;
  total: number;
  error?: string | null;
  /** Shown under the progress bar, e.g. while a cut-off download is resumed. */
  note?: string | null;
  staged?: Staged | null;
  meta?: InstallMeta | null;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) => invoke<Settings>("update_settings", { settings }),
  detectZzmi: () => invoke<string | null>("detect_zzmi"),
  zzmiStatus: () => invoke<ZzmiStatus>("zzmi_status"),
  openPath: (which: "mods" | "zzmi") => invoke<void>("open_path", { which }),
  launchGame: (vanilla: boolean) => invoke<void>("launch_game", { vanilla }),

  getLibrary: () => invoke<LibraryView>("get_library"),
  setModEnabled: (id: string, enabled: boolean) => invoke<void>("set_mod_enabled", { id, enabled }),
  modClashes: (id: string) => invoke<string[]>("mod_clashes", { id }),
  uninstallMod: (id: string) => invoke<void>("uninstall_mod", { id }),
  reloadGame: () => invoke<boolean>("reload_game"),
  gamePatchStatus: () => invoke<PatchStatus>("game_patch_status"),
  openFixer: () => invoke<void>("open_fixer"),
  patchModsOk: (ids: string[]) => invoke<void>("patch_mods_ok", { ids }),
  libraryIssues: () => invoke<LibIssue[]>("library_issues"),
  setAllowBoth: (id: string, allow: boolean) => invoke<void>("set_allow_both", { id, allow }),
  renameMod: (id: string, name: string) => invoke<void>("rename_mod", { id, name }),
  overlayData: () => invoke<OverlayData>("overlay_data"),
  toggleOverlay: () => invoke<void>("toggle_overlay"),
  modHelp: (id: string) => invoke<ModHelp>("mod_help", { id }),
  openModFolder: (id: string) => invoke<void>("open_mod_folder", { id }),
  backupMods: (dest: string) => invoke<number>("backup_mods", { dest }),
  restoreMods: (src: string) => invoke<{ restored: number; skipped: number }>("restore_mods", { src }),
  clearDownloadCache: () => invoke<number>("clear_download_cache"),
  applyProfile: (id: string) => invoke<void>("apply_profile", { id }),
  createProfile: (name: string, copyCurrent: boolean) => invoke<Profile>("create_profile", { name, copyCurrent }),
  renameProfile: (id: string, name: string) => invoke<void>("rename_profile", { id, name }),
  deleteProfile: (id: string) => invoke<void>("delete_profile", { id }),

  stageLocal: (path: string) => invoke<Staged>("stage_local", { path }),
  finalizeInstall: (stagingId: string, choices: number[], meta: InstallMeta) =>
    invoke<InstalledMod>("finalize_install", { stagingId, choices, meta }),
  cancelInstall: (stagingId: string) => invoke<void>("cancel_install", { stagingId }),
  installFromGamebanana: (modId: number, fileId: number, meta: InstallMeta) =>
    invoke<void>("install_from_gamebanana", { modId, fileId, meta }),

  gamebananaGet: <T = unknown>(path: string, query: Record<string, string | number | boolean>) =>
    invoke<T>("gamebanana_get", { path, query: Object.entries(query).map(([k, v]) => [k, String(v)]) }),
};

export function formatBytes(n: number): string {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB"];
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)));
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${u[i]}`;
}

export function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(n);
}

export function timeAgo(ms: number): string {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))}m ago`;
  if (s < 86400) return `${Math.round(s / 3600)}h ago`;
  if (s < 86400 * 30) return `${Math.round(s / 86400)}d ago`;
  if (s < 86400 * 365) return `${Math.round(s / (86400 * 30))}mo ago`;
  return `${Math.round(s / (86400 * 365))}y ago`;
}
