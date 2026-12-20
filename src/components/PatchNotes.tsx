import { getVersion } from "@tauri-apps/api/app";
import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { allNotes, notesFor } from "../lib/changelog";
import { Button, Modal } from "./ui";

/** Bold (**x**) and code (`x`) in one line of notes. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((t, i) =>
    t.startsWith("**") ? (
      <strong key={i} className="text-fg">
        {t.slice(2, -2)}
      </strong>
    ) : t.startsWith("`") ? (
      <code key={i} className="rounded bg-panel-2 px-1 text-xs">
        {t.slice(1, -1)}
      </code>
    ) : (
      t
    ),
  );
}

/** Renders the small Markdown subset CHANGELOG.md uses. */
export function Notes({ text }: { text: string }) {
  return (
    <div className="space-y-1.5 text-sm text-muted">
      {text.split("\n").map((l, i) => {
        if (l.startsWith("### ")) return <div key={i} className="pt-2 text-xs font-semibold tracking-wide text-fg uppercase">{l.slice(4)}</div>;
        if (l.startsWith("- "))
          return (
            <div key={i} className="flex gap-2">
              <span className="text-accent">•</span>
              <span>{inline(l.slice(2))}</span>
            </div>
          );
        return l.trim() ? <p key={i}>{inline(l)}</p> : null;
      })}
    </div>
  );
}

export function NotesModal({ title, children, onClose }: { title: string; children: ReactNode; onClose: () => void }) {
  return (
    <Modal open onClose={onClose}>
      <div className="flex max-h-[80vh] flex-col p-5">
        <h2 className="mb-3 text-lg font-semibold">{title}</h2>
        <div className="selectable min-h-0 flex-1 overflow-auto pr-1">{children}</div>
        <div className="mt-4 flex justify-end">
          <Button variant="primary" onClick={onClose}>
            Got it
          </Button>
        </div>
      </div>
    </Modal>
  );
}

/** Every version's notes (Settings > About). */
export function AllNotesModal({ onClose }: { onClose: () => void }) {
  return (
    <NotesModal title="Patch notes" onClose={onClose}>
      <div className="space-y-5">
        {allNotes().map((n) => (
          <div key={n.version}>
            <div className="text-base font-semibold">{n.version}</div>
            <Notes text={n.notes} />
          </div>
        ))}
      </div>
    </NotesModal>
  );
}

const SEEN_KEY = "zmm.lastSeenVersion";

/** After an update, show that version's notes once. (Versions before
 * v0.2.2 didn't record what was seen, so a missing record counts as older.) */
export function WhatsNew() {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    getVersion().then((v) => {
      const seen = localStorage.getItem(SEEN_KEY);
      localStorage.setItem(SEEN_KEY, v);
      if (seen !== v && notesFor(v)) setVersion(v);
    });
  }, []);
  if (!version) return null;
  return (
    <NotesModal title={`What's new in v${version}`} onClose={() => setVersion(null)}>
      <Notes text={notesFor(version)} />
    </NotesModal>
  );
}
