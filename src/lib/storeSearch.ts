// The Mods Store's search, filters and page live here instead of in the page
// component, so they survive switching to Downloads or My Mods and back.
import { create } from "zustand";

export interface StoreSearch {
  query: string;
  category: string;
  agent: string;
  hideInstalled: boolean;
  favOnly: boolean;
  sort: string;
  /** "" (any date), "added" (uploaded) or "updated". */
  dateField: "" | "added" | "updated";
  /** "7", "30", "90" (days) or "custom". */
  datePreset: string;
  dateFrom: string; // yyyy-mm-dd, custom range
  dateTo: string;
  page: number;
  /** Search the page number belongs to; a different search goes back to page 1. */
  pageKey: string;
  scrollTop: number;
}

type Value<K extends keyof StoreSearch> = StoreSearch[K] | ((prev: StoreSearch[K]) => StoreSearch[K]);

export const useStoreSearch = create<StoreSearch & { set: <K extends keyof StoreSearch>(k: K, v: Value<K>) => void }>((set) => ({
  query: "",
  category: "",
  agent: "",
  hideInstalled: false,
  favOnly: false,
  sort: "",
  dateField: "",
  datePreset: "30",
  dateFrom: "",
  dateTo: "",
  page: 1,
  pageKey: "",
  scrollTop: 0,
  set: (k, v) => set((s) => ({ [k]: typeof v === "function" ? (v as (p: unknown) => unknown)(s[k]) : v }) as Partial<StoreSearch>),
}));

/** useState-style access to one field. */
export function useSearchField<K extends keyof StoreSearch>(k: K): [StoreSearch[K], (v: Value<K>) => void] {
  const value = useStoreSearch((s) => s[k]);
  const set = useStoreSearch((s) => s.set);
  return [value, (v) => set(k, v)];
}
