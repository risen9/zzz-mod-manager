import type { InstallMeta, ProviderId } from "../api";

export interface ModSummary {
  source: ProviderId;
  id: number;
  name: string;
  author: string;
  summary: string;
  thumbnail?: string;
  /** Agent (subcategory) when there is one, else the category. */
  category: string;
  likes: number;
  downloads?: number;
  views?: number;
  updatedAt: number; // ms epoch
  createdAt?: number; // ms epoch
  adult: boolean;
  url: string;
}

export interface ModFile {
  id: number;
  name: string;
  version: string;
  size: number;
  description: string;
  uploadedAt: number;
  /** Main/primary file the UI should suggest first. */
  primary: boolean;
  /** Old versions; hidden by default. */
  archived: boolean;
}

export interface ModDetail extends ModSummary {
  descriptionHtml: string;
  images: string[];
  files: ModFile[];
}

export interface Category {
  id: string;
  name: string;
  count?: number;
}

export interface SearchParams {
  query: string;
  category: string; // "" = all
  agent: string; // agent subcategory id, "" = all
  sort: string;
  page: number; // 1-based
  showAdult: boolean;
  /** Only mods uploaded ("added") or last updated ("updated") in [from, to] (ms epoch, either end open). */
  date?: { field: "added" | "updated"; from?: number; to?: number };
}

export interface SearchResult {
  items: ModSummary[];
  total: number;
  perPage: number;
  /** A date range had more mods than the app scans; only the newest ones are shown. */
  truncated?: boolean;
}

export interface ModProvider {
  id: ProviderId;
  name: string;
  /** One line shown under the store title. */
  blurb: string;
  sorts: { id: string; label: string }[];
  categories(): Promise<Category[]>;
  /** One entry per playable agent (GameBanana's Character Skins subcategories). */
  agents(): Promise<Category[]>;
  search(p: SearchParams): Promise<SearchResult>;
  details(id: number): Promise<ModDetail>;
  install(mod: ModDetail, file: ModFile): Promise<void>;
}

export function metaFor(mod: ModDetail, file: ModFile): InstallMeta {
  return {
    name: mod.name,
    author: mod.author,
    version: file.version || "",
    summary: mod.summary,
    thumbnailUrl: mod.thumbnail ?? null,
    category: mod.category,
    source: { provider: mod.source, modId: mod.id, fileId: file.id, fileName: file.name, fileVersion: file.version },
  };
}
