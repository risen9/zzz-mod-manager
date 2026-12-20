import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import type { DownloadEvent } from "../lib/api";
import { api, formatBytes } from "../lib/api";
import { afterInstalled } from "../lib/install";
import { errText, useUi } from "../lib/store";
import { Button, Modal } from "./ui";

/** Shown when an archive holds several mod folders (e.g. outfit variants):
 * the user ticks which ones to install. */
export function ChoiceModal({ download, onDone }: { download: DownloadEvent | null; onDone: () => void }) {
  const [picked, setPicked] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const { toast, upsertDownload } = useUi();
  const qc = useQueryClient();
  useEffect(() => setPicked([]), [download?.id]);
  if (!download?.staged) return null;
  const opts = download.staged.scan.options;

  const install = async () => {
    setBusy(true);
    try {
      await api.finalizeInstall(download.staged!.stagingId, picked, download.meta ?? { name: download.name, author: "", version: "", summary: "", category: "" });
      upsertDownload({ ...download, status: "installed", staged: null });
      afterInstalled(download);
      toast(`Installed ${download.name}`, "ok");
      qc.invalidateQueries({ queryKey: ["library"] });
      onDone();
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      setBusy(false);
    }
  };
  const cancel = async () => {
    await api.cancelInstall(download.staged!.stagingId).catch(() => {});
    upsertDownload({ ...download, status: "error", error: "Install cancelled", staged: null });
    onDone();
  };

  return (
    <Modal open onClose={cancel}>
      <div className="p-5">
        <h2 className="text-lg font-semibold">Choose what to install</h2>
        <p className="mt-1 text-sm text-muted">
          <span className="text-fg">{download.name}</span> comes with {opts.length} versions. Usually you want one: two versions of the same outfit clash in game.
        </p>
        <div className="mt-4 max-h-80 space-y-1.5 overflow-auto">
          {opts.map((o, i) => (
            <label key={i} className="flex cursor-pointer items-center gap-3 rounded-md border border-line bg-panel-2 px-3 py-2 hover:border-muted">
              <input
                type="checkbox"
                className="accent-[var(--color-accent)]"
                checked={picked.includes(i)}
                onChange={(e) => setPicked(e.target.checked ? [...picked, i] : picked.filter((x) => x !== i))}
              />
              <div className="min-w-0 flex-1">
                <div className="truncate text-sm">{o.label || "Main folder"}</div>
                <div className="truncate text-xs text-muted">
                  {[...o.inis, o.shaderFixes ? `${o.shaderFixes} ShaderFixes files` : ""].filter(Boolean).join(", ")} · {o.fileCount} files
                </div>
              </div>
              <div className="text-xs text-muted">{formatBytes(o.size)}</div>
            </label>
          ))}
        </div>
        {download.staged.scan.ignored.length > 0 && (
          <p className="mt-3 text-xs text-muted">Not installed (programs or tools): {download.staged.scan.ignored.join(", ")}</p>
        )}
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" onClick={cancel}>
            Cancel
          </Button>
          <Button variant="primary" disabled={!picked.length || busy} onClick={install}>
            Install {picked.length > 1 ? `${picked.length} versions` : ""}
          </Button>
        </div>
      </div>
    </Modal>
  );
}
