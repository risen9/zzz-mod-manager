import { keepPreviousData, useQuery } from "@tanstack/react-query";
import clsx from "clsx";
import { ChevronLeft, ChevronRight, EyeOff, Search, Star, Store as StoreIcon } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ModCard } from "../components/ModCard";
import { ModDetails } from "../components/ModDetails";
import { QuickInstall } from "../components/QuickInstall";
import { Empty, PageHeader, Spinner } from "../components/ui";
import type { LibraryView, Settings } from "../lib/api";
import { formatCount } from "../lib/api";
import { agentOf } from "../lib/agents";
import { usePrefs } from "../lib/prefs";
import type { ModSummary, SearchParams } from "../lib/sources";
import { providers } from "../lib/sources";
import { useSearchField, useStoreSearch } from "../lib/storeSearch";
import { errText } from "../lib/store";
import { useInstalled } from "../lib/useInstalled";

function useDebounced<T>(v: T, ms = 350) {
  const [d, setD] = useState(v);
  useEffect(() => {
    const t = setTimeout(() => setD(v), ms);
    return () => clearTimeout(t);
  }, [v, ms]);
  return d;
}

const sel = "rounded-md border border-line bg-panel px-3 py-2 text-sm outline-none";

const DAY = 86_400_000;
const startOfDay = (t: number) => {
  const d = new Date(t);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
};
/** The picked date range in ms, stable within a day so results can be cached. */
function dateRange(field: string, preset: string, from: string, to: string): SearchParams["date"] {
  if (field !== "added" && field !== "updated") return undefined;
  if (preset === "custom") {
    const f = from ? new Date(`${from}T00:00:00`).getTime() : undefined;
    const t = to ? new Date(`${to}T00:00:00`).getTime() + DAY - 1 : undefined;
    return f || t ? { field, from: f, to: t } : undefined;
  }
  return { field, from: startOfDay(Date.now()) - (Number(preset) || 30) * DAY };
}

export function StorePage({ settings, library }: { settings?: Settings; library?: LibraryView }) {
  const provider = providers.gamebanana;
  const [query, setQuery] = useSearchField("query");
  const [category, setCategory] = useSearchField("category");
  const [agent, setAgent] = useSearchField("agent");
  const [hideInstalled, setHideInstalled] = useSearchField("hideInstalled");
  const [favOnly, setFavOnly] = useSearchField("favOnly");
  const [storedSort, setSort] = useSearchField("sort");
  const sort = provider.sorts.some((x) => x.id === storedSort) ? storedSort : provider.sorts[0].id;
  const [page, setPage] = useSearchField("page");
  const [dateField, setDateField] = useSearchField("dateField");
  const [datePreset, setDatePreset] = useSearchField("datePreset");
  const [dateFrom, setDateFrom] = useSearchField("dateFrom");
  const [dateTo, setDateTo] = useSearchField("dateTo");
  const date = dateRange(dateField, datePreset, dateFrom, dateTo);
  const [open, setOpen] = useState<ModSummary | null>(null);
  const [quick, setQuick] = useState<ModSummary | null>(null);
  const q = useDebounced(query);

  const searchKey = JSON.stringify([q, category, agent, sort, date]);
  useEffect(() => {
    const st = useStoreSearch.getState();
    if (st.pageKey === searchKey) return;
    if (st.pageKey) {
      setPage(1);
      st.set("scrollTop", 0);
    }
    st.set("pageKey", searchKey);
  }, [searchKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const cats = useQuery({ queryKey: ["categories"], queryFn: () => provider.categories(), staleTime: 60 * 60_000 });
  const agents = useQuery({ queryKey: ["agents"], queryFn: () => provider.agents(), staleTime: 60 * 60_000 });
  const res = useQuery({
    queryKey: ["search", q, category, agent, sort, page, settings?.showAdult, date],
    queryFn: () => provider.search({ query: q, category, agent, sort, page, showAdult: !!settings?.showAdult, date }),
    placeholderData: keepPreviousData,
    enabled: !favOnly,
  });

  const installed = useInstalled(library);
  const scroller = useRef<HTMLDivElement>(null);
  const restored = useRef(false);
  useLayoutEffect(() => {
    if (restored.current || !scroller.current || !(favOnly || res.data)) return;
    restored.current = true;
    scroller.current.scrollTop = useStoreSearch.getState().scrollTop;
  });

  const favorites = usePrefs((s) => s.favorites);
  const agentName = agents.data?.find((a) => a.id === agent)?.name;
  const favList = useMemo(() => {
    const words = q.trim().toLowerCase();
    return Object.values(favorites)
      .filter((m) => !words || m.name.toLowerCase().includes(words) || m.author.toLowerCase().includes(words))
      .filter((m) => !agentName || agentOf(m) === agentOf({ name: agentName }))
      .filter((m) => settings?.showAdult || !m.adult)
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [favorites, q, agentName, settings?.showAdult]);
  const items = (favOnly ? favList : (res.data?.items ?? [])).filter((m) => !hideInstalled || !installed.mods.has(`${m.source}:${m.id}`));
  const totalPages = !favOnly && res.data ? Math.max(1, Math.ceil(res.data.total / res.data.perPage)) : 1;

  return (
    <div className="flex h-full flex-col">
      <PageHeader title="Mods Store" subtitle={provider.blurb} />
      <div className="flex flex-wrap items-center gap-2 px-6 py-3">
        <div className="relative min-w-64 flex-1">
          <Search size={15} className="absolute top-1/2 left-3 -translate-y-1/2 text-muted" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search GameBanana… (try an agent or outfit)"
            className="w-full rounded-md border border-line bg-panel py-2 pr-3 pl-9 text-sm outline-none focus:border-accent"
          />
        </div>
        <select value={agent} onChange={(e) => setAgent(e.target.value)} className={sel}>
          <option value="">All agents</option>
          {agents.data?.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
              {a.count != null ? ` (${a.count})` : ""}
            </option>
          ))}
        </select>
        <select value={category} onChange={(e) => setCategory(e.target.value)} className={sel} disabled={!!agent} title={agent ? "An agent is picked, so this is Character Skins" : undefined}>
          <option value="">All categories</option>
          {cats.data?.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
              {c.count != null ? ` (${c.count})` : ""}
            </option>
          ))}
        </select>
        <select value={sort} onChange={(e) => setSort(e.target.value)} className={sel}>
          {provider.sorts.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </select>
        <select value={dateField} onChange={(e) => setDateField(e.target.value as "" | "added" | "updated")} className={sel} title="Filter by upload or update date">
          <option value="">Any date</option>
          <option value="added">Uploaded in…</option>
          <option value="updated">Updated in…</option>
        </select>
        {dateField && (
          <select value={datePreset} onChange={(e) => setDatePreset(e.target.value)} className={sel}>
            <option value="7">the last week</option>
            <option value="30">the last month</option>
            <option value="90">the last 3 months</option>
            <option value="custom">a date range…</option>
          </select>
        )}
        {dateField && datePreset === "custom" && (
          <span className="flex items-center gap-1 text-sm text-muted">
            <input type="date" value={dateFrom} max={dateTo || undefined} onChange={(e) => setDateFrom(e.target.value)} className={sel} aria-label="From" />
            to
            <input type="date" value={dateTo} min={dateFrom || undefined} onChange={(e) => setDateTo(e.target.value)} className={sel} aria-label="To" />
          </span>
        )}
        <button
          onClick={() => setFavOnly(!favOnly)}
          title="Show only your favorites"
          className={clsx("flex items-center gap-2 rounded-md border px-3 py-2 text-sm", favOnly ? "border-accent text-fg" : "border-line bg-panel text-muted hover:text-fg")}
        >
          <Star size={15} fill={favOnly ? "currentColor" : "none"} className={favOnly ? "text-accent" : ""} /> Favorites
          {Object.keys(favorites).length > 0 && <span className="text-xs text-muted">{favList.length}</span>}
        </button>
        <button
          onClick={() => setHideInstalled(!hideInstalled)}
          title="Hide mods you already have"
          className={clsx("flex items-center gap-2 rounded-md border px-3 py-2 text-sm", hideInstalled ? "border-accent text-fg" : "border-line bg-panel text-muted hover:text-fg")}
        >
          <EyeOff size={15} className={hideInstalled ? "text-accent" : ""} /> Hide installed
        </button>
      </div>

      <div ref={scroller} onScroll={(e) => useStoreSearch.getState().set("scrollTop", e.currentTarget.scrollTop)} className="relative flex-1 overflow-auto px-6 pb-6">
        {!favOnly && res.isFetching && (
          <div className="absolute top-1 right-6">
            <Spinner />
          </div>
        )}
        {!favOnly && res.data?.truncated && (
          <div className="mb-3 rounded-md border border-line bg-panel p-2 text-xs text-muted">This date range has more mods than the store scans at once, so only the 3000 most recent are included. Pick a shorter range or an agent to see them all.</div>
        )}
        {!favOnly && date && res.isFetching && (!res.data || res.isPlaceholderData) && <div className="mb-3 text-xs text-muted">Scanning GameBanana for mods in that date range…</div>}
        {!favOnly && res.error && <div className="rounded-md border border-danger/40 bg-danger/10 p-3 text-sm text-danger">{errText(res.error)}</div>}
        {favOnly && !items.length && (
          <Empty icon={<Star size={40} />} title="No favorites here yet">
            Press the star on a mod to keep it here. Favorites only use the search box and the agent filter.
          </Empty>
        )}
        {!favOnly && res.data && items.length === 0 && (
          <Empty icon={<StoreIcon size={40} />} title="No mods on this page">
            {res.data.total > 0 && q ? "Searching with an agent or category picked only shows matches from each page of results. Try the next page or clear the filter." : "Try another search, agent or category."}
          </Empty>
        )}
        <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-4">
          {items.map((m) => (
            <ModCard
              key={`${m.source}-${m.id}`}
              mod={m}
              installed={installed.mods.has(`${m.source}:${m.id}`)}
              blurAdult={settings?.blurAdult !== false}
              onOpen={() => setOpen(m)}
              onDownload={() => setQuick(m)}
            />
          ))}
        </div>
        {!favOnly && res.data && totalPages > 1 && (
          <div className="mt-6 flex items-center justify-center gap-3 text-sm">
            <button disabled={page <= 1} onClick={() => setPage(page - 1)} className="rounded-md border border-line p-1.5 disabled:opacity-40">
              <ChevronLeft size={16} />
            </button>
            <span className="text-muted">
              Page {page} of {formatCount(totalPages)} · {formatCount(res.data.total)} mods
            </span>
            <button disabled={page >= totalPages} onClick={() => setPage(page + 1)} className="rounded-md border border-line p-1.5 disabled:opacity-40">
              <ChevronRight size={16} />
            </button>
          </div>
        )}
      </div>
      <QuickInstall mod={quick} installed={installed.files} onClose={() => setQuick(null)} />
      <ModDetails mod={open} onClose={() => setOpen(null)} installedFileIds={installed.files} blurAdult={settings?.blurAdult !== false} />
    </div>
  );
}
