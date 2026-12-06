import DOMPurify from "dompurify";
import { api } from "../api";
import type { Category, ModDetail, ModFile, ModProvider, ModSummary, SearchParams } from "./types";
import { metaFor } from "./types";

const GAME_ID = 19567;
const PER_PAGE = 24;

interface GbImage {
  _sBaseUrl: string;
  _sFile: string;
  _sFile530?: string;
  _sFile220?: string;
}

interface GbRecord {
  _idRow: number;
  _sName: string;
  _sProfileUrl: string;
  _tsDateAdded: number;
  _tsDateModified: number;
  _tsDateUpdated?: number;
  _aPreviewMedia?: { _aImages?: GbImage[] };
  _aSubmitter?: { _sName: string };
  _aRootCategory?: { _sName: string };
  _aSubCategory?: { _sName: string };
  _aCategory?: { _sName: string };
  _aSuperCategory?: { _sName: string };
  _sVersion?: string;
  _sInitialVisibility?: string;
  _bHasContentRatings?: boolean;
  _bIsNsfw?: boolean;
  _nLikeCount?: number;
  _nViewCount?: number;
  _nDownloadCount?: number;
}

const img = (i: GbImage, size: "220" | "530" | "full") =>
  `${i._sBaseUrl}/${size === "full" ? i._sFile : (size === "530" ? i._sFile530 : i._sFile220) ?? i._sFile}`;

function toSummary(r: GbRecord): ModSummary {
  const first = r._aPreviewMedia?._aImages?.[0];
  return {
    source: "gamebanana",
    id: r._idRow,
    name: r._sName,
    author: r._aSubmitter?._sName ?? "",
    summary: "",
    thumbnail: first ? img(first, "530") : undefined,
    category: r._aSubCategory?._sName ?? r._aCategory?._sName ?? r._aRootCategory?._sName ?? "",
    likes: r._nLikeCount ?? 0,
    views: r._nViewCount ?? 0,
    downloads: r._nDownloadCount,
    updatedAt: (r._tsDateUpdated || r._tsDateModified || r._tsDateAdded) * 1000,
    createdAt: r._tsDateAdded * 1000,
    // GameBanana hides rated content by default; treat that as adult.
    adult: Boolean(r._bIsNsfw || r._sInitialVisibility === "hide"),
    url: r._sProfileUrl || `https://gamebanana.com/mods/${r._idRow}`,
  };
}

interface GbCategory {
  _idRow: number;
  _sName: string;
  _nItemCount: number;
  _nCategoryCount: number;
}

let rootCache: Promise<GbCategory[]> | null = null;
const roots = () =>
  (rootCache ??= api
    .gamebananaGet<GbCategory[]>("Mod/Categories", { _idGameRow: GAME_ID, _sSort: "a_to_z", _bShowEmpty: true })
    .catch((e) => {
      rootCache = null;
      throw e;
    }));

let agentCache: Promise<Category[]> | null = null;
/** Agents come from the "Character Skins" subcategories, so new agents show
 * up as soon as GameBanana adds them. */
const agents = () =>
  (agentCache ??= (async () => {
    const skins = (await roots()).find((r) => /character/i.test(r._sName));
    if (!skins) return [];
    const subs = await api.gamebananaGet<GbCategory[]>("Mod/Categories", { _idCategoryRow: skins._idRow, _sSort: "a_to_z", _bShowEmpty: true });
    return subs.map((s) => ({ id: String(s._idRow), name: s._sName, count: s._nItemCount }));
  })().catch((e) => {
    agentCache = null;
    throw e;
  }));

const INDEX_SORT: Record<string, string> = {
  likes: "Generic_MostLiked",
  downloads: "Generic_MostDownloaded",
  views: "Generic_MostViewed",
  updated: "Generic_LatestModified",
  newest: "Generic_Newest",
};
const SEARCH_ORDER: Record<string, string> = { likes: "popularity", downloads: "popularity", views: "popularity", updated: "udate", newest: "date" };

export const gamebanana: ModProvider = {
  id: "gamebanana",
  name: "GameBanana",
  blurb: "Zenless Zone Zero mods from GameBanana. Every install is one click.",
  sorts: [
    { id: "likes", label: "Most liked" },
    { id: "downloads", label: "Most downloaded" },
    { id: "views", label: "Most viewed" },
    { id: "updated", label: "Recently updated" },
    { id: "newest", label: "Newest" },
  ],

  categories: async () => (await roots()).map((r) => ({ id: String(r._idRow), name: r._sName, count: r._nItemCount })),
  agents,

  async search(p: SearchParams) {
    const q = p.query.trim();
    let records: GbRecord[];
    let total: number;
    let perPage: number;
    if (q) {
      // Text search can't filter by category on the server, so the page is
      // filtered here (pages can come back shorter than 15).
      const d = await api.gamebananaGet<{ _aRecords: GbRecord[]; _aMetadata: { _nRecordCount: number; _nPerpage: number } }>("Util/Search/Results", {
        _sModelName: "Mod",
        _idGameRow: GAME_ID,
        _sSearchString: q,
        _sOrder: SEARCH_ORDER[p.sort] ?? "best_match",
        _nPage: p.page,
      });
      records = d._aRecords ?? [];
      total = d._aMetadata?._nRecordCount ?? records.length;
      perPage = d._aMetadata?._nPerpage || 15;
      const agentName = p.agent ? (await agents()).find((a) => a.id === p.agent)?.name : undefined;
      const catName = p.category ? (await roots()).find((r) => String(r._idRow) === p.category)?._sName : undefined;
      records = records.filter((r) => (!agentName || r._aSubCategory?._sName === agentName) && (!catName || r._aRootCategory?._sName === catName));
    } else {
      const query: Record<string, string | number> = {
        _nPage: p.page,
        _nPerpage: PER_PAGE,
        _sSort: INDEX_SORT[p.sort] ?? INDEX_SORT.likes,
        "_aFilters[Generic_Game]": GAME_ID,
      };
      const cat = p.agent || p.category;
      if (cat) query["_aFilters[Generic_Category]"] = cat;
      const d = await api.gamebananaGet<{ _aRecords: GbRecord[]; _aMetadata: { _nRecordCount: number } }>("Mod/Index", query);
      records = d._aRecords ?? [];
      total = d._aMetadata?._nRecordCount ?? records.length;
      perPage = PER_PAGE;
    }
    const items = records.map(toSummary).filter((m) => p.showAdult || !m.adult);
    return { items, total, perPage };
  },

  async details(id: number): Promise<ModDetail> {
    const r = await api.gamebananaGet<
      GbRecord & {
        _sText?: string;
        _sDescription?: string;
        _aFiles?: { _idRow: number; _sFile: string; _nFilesize: number; _tsDateAdded: number; _sDescription?: string; _sVersion?: string; _bIsArchived?: boolean }[];
      }
    >(`Mod/${id}/ProfilePage`, {});
    const files: ModFile[] = (r._aFiles ?? [])
      .map((f, i) => ({
        id: f._idRow,
        name: f._sFile,
        version: f._sVersion ?? r._sVersion ?? "",
        size: f._nFilesize,
        description: f._sDescription ?? "",
        uploadedAt: f._tsDateAdded * 1000,
        primary: i === 0,
        archived: Boolean(f._bIsArchived),
      }))
      .sort((a, b) => b.uploadedAt - a.uploadedAt);
    const s = toSummary(r);
    return {
      ...s,
      category: r._aCategory?._sName ?? s.category,
      summary: r._sDescription ?? "",
      descriptionHtml: DOMPurify.sanitize(r._sText ?? ""),
      images: (r._aPreviewMedia?._aImages ?? []).map((i) => img(i, "full")),
      files,
    };
  },

  async install(mod, file) {
    await api.installFromGamebanana(mod.id, file.id, metaFor(mod, file));
  },
};
