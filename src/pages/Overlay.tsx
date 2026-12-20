import { useQuery } from "@tanstack/react-query";
import clsx from "clsx";
import { useEffect, useLayoutEffect } from "react";
import type { ModKeys } from "../lib/api";
import { api } from "../lib/api";
import { describe, prettyHotkey, prettyKey } from "../lib/keys";
import { applyAccent, usePrefs } from "../lib/prefs";
import { errText } from "../lib/store";

const COL_WIDTH = 330;
const ROW_PX = 24;
const MOD_HEADER_PX = 38;

/** How many columns the list needs to fit the screen height (at most 4). */
function columnsFor(mods: ModKeys[]): number {
  const rows = mods.reduce(
    (n, m) => n + MOD_HEADER_PX + m.keys.length * ROW_PX,
    0,
  );
  const usable = window.innerHeight * 0.8;
  return Math.max(1, Math.min(4, Math.ceil(rows / usable)));
}

/** The in-game overlay: a click-through window over the game, opened and
 * closed with the overlay hotkey. Lists the hotkeys of every enabled mod. */
export function Overlay() {
  const data = useQuery({
    queryKey: ["overlay"],
    queryFn: api.overlayData,
    staleTime: 0,
  });
  const accent = usePrefs((s) => s.accent);
  useEffect(() => applyAccent(accent), [accent]);
  useLayoutEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  const d = data.data;
  const mods = d?.mods ?? [];
  const cols = columnsFor(mods);
  const total = mods.reduce((n, m) => n + m.keys.length, 0);

  return (
    <div
      className={clsx(
        "fixed top-[6vh] flex max-h-[88vh] flex-col",
        d?.side === "left" ? "left-6" : "right-6",
      )}
    >
      <div
        className="flex min-h-0 flex-col overflow-hidden rounded-xl border border-white/10 text-white shadow-2xl"
        style={{
          background: `rgba(10, 10, 14, ${d?.opacity ?? 0.85})`,
          width: cols * COL_WIDTH + 24,
        }}
      >
        <div className="border-b border-white/10 px-4 py-2.5">
          <div className="flex items-baseline justify-between gap-3 text-sm font-semibold">
            Mod hotkeys
            {d && (
              <span className="text-xs font-normal text-white/50">
                {total} keys · {mods.length} mods
              </span>
            )}
          </div>
          {d && (
            <div className="mt-0.5 text-[11px] text-white/50">
              {prettyHotkey(d.hotkey)} hides this · F10 reloads mods after
              changes
            </div>
          )}
        </div>
        <div
          className="min-h-0 overflow-hidden px-3 py-2"
          style={{
            columnCount: cols,
            columnGap: 12,
            columnFill: "auto",
            maxHeight: "80vh",
          }}
        >
          {data.error && (
            <div className="p-2 text-sm text-red-300">
              {errText(data.error)}
            </div>
          )}
          {d && !mods.length && (
            <div className="p-2 text-sm text-white/60">
              None of your enabled mods define hotkeys in their .ini files.
            </div>
          )}
          {mods.map((m) => (
            <div
              key={m.id}
              className="mb-2 break-inside-avoid rounded-lg bg-white/[0.04] px-2.5 py-1.5"
            >
              <div className="flex items-baseline gap-2 pb-1">
                <span className="truncate text-[13px] font-semibold text-accent">
                  {m.name}
                </span>
                {m.category && (
                  <span className="shrink-0 truncate text-[10px] text-white/40">
                    {m.category}
                  </span>
                )}
              </div>
              <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-2.5 gap-y-1.5 pb-0.5 text-xs">
                {m.keys.map((k, i) => (
                  <div key={i} className="contents" title={k.comment}>
                    <kbd className="justify-self-start rounded border border-white/20 bg-white/10 px-1.5 py-px font-mono text-[11px] whitespace-nowrap">
                      {prettyKey(k.key)}
                      {k.back && (
                        <span className="text-white/50">
                          {" "}
                          / {prettyKey(k.back)}
                        </span>
                      )}
                    </kbd>
                    <span className="truncate text-white/80">
                      {describe(k).split("\n")[0]}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
