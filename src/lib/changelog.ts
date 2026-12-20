import changelog from "../../CHANGELOG.md?raw";

/** Patch notes for one version from CHANGELOG.md, without its heading ("" if none). */
export function notesFor(version: string): string {
  const v = version.replace(/^v/, "");
  const parts = changelog.split(/^## /m);
  const sec = parts.find((p) => p.startsWith(`v${v}\n`) || p.startsWith(`v${v}\r\n`));
  return sec ? sec.slice(sec.indexOf("\n") + 1).trim() : "";
}

/** Every version's notes, newest first. */
export function allNotes(): { version: string; notes: string }[] {
  return changelog
    .split(/^## /m)
    .slice(1)
    .map((p) => ({ version: p.slice(0, p.indexOf("\n")).trim(), notes: p.slice(p.indexOf("\n") + 1).trim() }));
}
