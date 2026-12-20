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
// ---------- date filter ----------
// GameBanana's API can't filter by date, so a date range is fetched by paging
// through the matching date sort ("Newest" for uploads, "Recently updated"
// for updates) until the start of the range, then sorted and paged here.
const RANGE_PAGE = 50;
const RANGE_MAX_PAGES = 60; // 3000 mods
const rangeCache = new Map<string, Promise<{ records: GbRecord[]; truncated: boolean }>>();

const stamp = (r: GbRecord, field: "added" | "updated") => (field === "added" ? r._tsDateAdded : r._tsDateModified || r._tsDateAdded) * 1000;

async function fetchRange(field: "added" | "updated", from: number, to: number, cat: string) {
  const sort = field === "added" ? "Generic_Newest" : "Generic_LatestModified";
  const out: GbRecord[] = [];
  let truncated = false;
  // A few pages at a time; stop once a page reaches past the start date.
  for (let start = 1; start <= RANGE_MAX_PAGES; start += 4) {
    const pages = await Promise.all(
      [0, 1, 2, 3].map((i) => {
        const query: Record<string, string | number> = { _nPage: start + i, _nPerpage: RANGE_PAGE, _sSort: sort, "_aFilters[Generic_Game]": GAME_ID };
        if (cat) query["_aFilters[Generic_Category]"] = cat;
        return api.gamebananaGet<{ _aRecords: GbRecord[] }>("Mod/Index", query).then((d) => d._aRecords ?? []);
      }),
    );
    let done = false;
    for (const recs of pages) {
      for (const r of recs) {
        const t = stamp(r, field);
        if (t < from) done = true;
        else if (t <= to) out.push(r);
      }
      if (recs.length < RANGE_PAGE) done = true;
    }
    if (done) return { records: out, truncated };
    if (start + 4 > RANGE_MAX_PAGES) truncated = true;
  }
  return { records: out, truncated };
}

const RANGE_SORT: Record<string, (r: GbRecord) => number> = {
  likes: (r) => r._nLikeCount ?? 0,
  downloads: (r) => r._nDownloadCount ?? 0,
  views: (r) => r._nViewCount ?? 0,
  updated: (r) => r._tsDateModified || r._tsDateAdded,
  newest: (r) => r._tsDateAdded,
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
    let truncated = false;
    const range = p.date && (p.date.from || p.date.to) ? { field: p.date.field, from: p.date.from ?? 0, to: p.date.to ?? Number.MAX_SAFE_INTEGER } : null;
    if (range && !q) {
      const cat = p.agent || p.category;
      const key = JSON.stringify([range, cat]);
      if (!rangeCache.has(key)) rangeCache.set(key, fetchRange(range.field, range.from, range.to, cat).catch((e) => (rangeCache.delete(key), Promise.reject(e))));
      const got = await rangeCache.get(key)!;
      truncated = got.truncated;
      const by = RANGE_SORT[p.sort] ?? RANGE_SORT.likes;
      const sorted = [...got.records].sort((a, b) => by(b) - by(a));
      total = sorted.length;
      perPage = PER_PAGE;
      records = sorted.slice((p.page - 1) * PER_PAGE, p.page * PER_PAGE);
    } else if (q) {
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
    // Text search with a date range: filter the page of results.
    if (range && q) records = records.filter((r) => stamp(r, range.field) >= range.from && stamp(r, range.field) <= range.to);
    const items = records.map(toSummary).filter((m) => p.showAdult || !m.adult);
    return { items, total, perPage, truncated };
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
