import { useState } from "react";
import type { ResultPageInfo } from "../analysis";
import { Dialog } from "../shared/Dialog";

export function ResultPageTabs({ pages, active, busy, onActivate }: { pages: ResultPageInfo[]; active?: string; busy: boolean; onActivate: (id: string) => void })
{
  return <div className="result-page-tabs" role="tablist" aria-label="Result pages" aria-busy={busy}>{pages.map((page, index) => <button key={page.id} role="tab" type="button" disabled={busy} tabIndex={page.id === active ? 0 : -1}
    aria-selected={page.id === active} aria-label={page.name.trim() ? page.name : `Unnamed result page ${index + 1}`} title={`${page.name}\n${page.title}\n${page.summary}`} onClick={() => onActivate(page.id)}
    onKeyDown={(event) =>
    {
      const next = event.key === "ArrowRight" ? (index + 1) % pages.length : event.key === "ArrowLeft" ? (index + pages.length - 1) % pages.length : event.key === "Home" ? 0 : event.key === "End" ? pages.length - 1 : null;
      if (next !== null) { event.preventDefault(); event.stopPropagation(); onActivate(pages[next].id); }
    }}>{page.name}</button>)}</div>;
}

export function ResultPageDialog({ kind, name, helpAvailable, onHelp, onCancel, onSubmit }: { kind: "rename" | "clear"; name: string; helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void; onSubmit: (name: string) => Promise<void> })
{
  const [draft, setDraft] = useState(name); const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  return <Dialog title={kind === "rename" ? "Page name" : "Clear all result pages"} busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitLabel={kind === "clear" ? "Discard" : "OK"}
    onHelp={() => { void onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() =>
    {
      setBusy(true); setError(""); void onSubmit(draft).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
    }}>
    {kind === "rename" ? <label className="dialog-field">Page name<input value={draft} onChange={(event) => { setDraft(event.target.value); setError(""); }} /></label>
      : <><p>Save the result pages before clearing them?</p><button type="button" disabled title="Save before clearing requires saving the complete results document.">Save...</button><p>Discard removes all result pages. Cancel keeps them.</p></>}
  </Dialog>;
}
