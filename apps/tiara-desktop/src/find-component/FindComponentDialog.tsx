import { useEffect, useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { SymbolBody, SymbolPreview } from "../Symbol";
import { paletteViewBox } from "../draftSymbols";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";
import type { FinderChoice, FinderInfo, FinderSelection, MatchPosition } from "./types";
import "./find-component.css";

interface Props
{
  initial: FinderInfo;
  onInsert: (choice: FinderChoice) => void;
  onClose: () => void;
}

export function FindComponentDialog({ initial, onInsert, onClose }: Props)
{
  const ref = useModal("[data-finder-query]");
  const title = useId();
  const historyId = useId();
  const resultsId = useId();
  const list = useRef<HTMLDivElement>(null);
  const [info, setInfo] = useState(initial);
  const current = useRef(initial);
  const inputVersion = useRef(0);
  const queue = useRef(Promise.resolve());
  const running = useRef(false);
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  function enqueue<T>(action: () => Promise<T>): Promise<T>
  {
    const request = queue.current.then(action);
    queue.current = request.then(() => {}, () => {});
    return request;
  }
  function apply(next: FinderInfo, version: number)
  {
    if (version === inputVersion.current) { current.current = next; setInfo(next); }
  }
  async function run(action: () => Promise<void>)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError(""); setStatus("");
    try { await enqueue(action); }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  function update(action: () => Promise<FinderInfo>, version = inputVersion.current)
  {
    setPending((count) => count + 1); setError(""); setStatus("");
    void enqueue(async () =>
    {
      if (version === inputVersion.current) { apply(await action(), version); }
    }).catch((reason) => setError(String(reason))).finally(() => setPending((count) => count - 1));
  }
  function input(query: string, position: MatchPosition | null)
  {
    const version = ++inputVersion.current;
    const next = { ...current.current, query, position, entries: [], total: 0, offset: 0, selected: null, selectedIndex: null,
      searched: false, canInsert: false, preview: null, basicKind: null, reason: null };
    current.current = next; setInfo(next);
    update(() => bridge.changeFinderInput(next.session, query, position), version);
  }
  function select(action: FinderSelection)
  {
    update(() => bridge.selectFinder(current.current.session, current.current.revision, action));
    list.current?.focus();
  }
  async function search()
  {
    const version = inputVersion.current;
    await run(async () => { apply(await bridge.searchFinder(current.current.session), version); list.current?.focus(); });
  }
  async function insert(id?: number)
  {
    await run(async () =>
    {
      if (id != null) { apply(await bridge.selectFinder(current.current.session, current.current.revision, { type: "select", id }), inputVersion.current); }
      const choice = await bridge.insertFinder(current.current.session, current.current.revision);
      onInsert(choice);
      await bridge.closeFinder(current.current.session); onClose();
    });
  }
  const close = () => run(async () => { await bridge.closeFinder(current.current.session); onClose(); });
  useEffect(() => { list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" }); }, [info.selected, info.offset]);
  return <dialog ref={ref} className="workbench-dialog finder-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      handleHelpKey(event, () => { if (!busy && info.helpAvailable) { void run(bridge.finderHelp); } });
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <form onSubmit={(event) => { event.preventDefault(); void search(); }}>
      <header><h2 id={title}>Find Component</h2><button type="button" aria-label="Close Find Component" disabled={busy} onClick={() => void close()}>×</button></header>
      <fieldset disabled={busy} className="dialog-fields finder-query">
        <label className="dialog-field">Component to find<input data-finder-query list={historyId} value={info.query} maxLength={1024}
          onChange={(event) => input(event.target.value, current.current.position)} /></label>
        <datalist id={historyId}>{info.history.map((query) => <option key={query} value={query} />)}</datalist>
        <label className="dialog-field">Match at<select value={info.position ?? ""} onChange={(event) => input(current.current.query, event.target.value ? event.target.value as MatchPosition : null)}>
          <option value="">Choose a position</option><option value="start">start</option><option value="anywhere">anywhere</option><option value="end">end</option>
        </select></label>
      </fieldset>
      <div className="finder-layout">
        <section aria-label="Search results">
          <div ref={list} role="listbox" tabIndex={0} aria-label="Matching components" aria-busy={busy || pending > 0}
            aria-activedescendant={info.selected != null ? `${resultsId}-${info.selected}` : undefined} className="finder-results"
            onKeyDown={(event) =>
            {
              if (busy) { event.preventDefault(); return; }
              const move = ({ ArrowUp: -1, ArrowDown: 1, PageUp: -8, PageDown: 8 } as Record<string, number>)[event.key];
              if (move) { event.preventDefault(); select({ type: "step", delta: move }); }
              else if (event.key === "Home" || event.key === "End") { event.preventDefault(); select({ type: event.key === "Home" ? "first" : "last" }); }
              else if (event.key === "Enter") { event.preventDefault(); if (current.current.canInsert) { void insert(); } }
              else if (!event.ctrlKey && !event.metaKey && !event.altKey && (event.key.length === 1 || event.key === "Backspace"))
              {
                event.preventDefault();
                const key = event.key === "Backspace" ? "\b" : event.key;
                const nowMs = performance.now() | 0;
                update(() => bridge.finderKey(current.current.session, current.current.revision, key, nowMs));
              }
            }}>
            {info.entries.map((entry, index) => <button key={entry.componentId} id={`${resultsId}-${entry.componentId}`} type="button" role="option" tabIndex={-1}
              aria-selected={info.selected === entry.componentId} aria-posinset={info.offset + index + 1} aria-setsize={info.total} disabled={busy}
              onMouseDown={(event) => { event.preventDefault(); list.current?.focus(); }}
              onClick={() => select({ type: "select", id: entry.componentId })} onDoubleClick={() => void insert(entry.componentId)}>
              <span>{entry.name}</span><small>{entry.category}</small>
            </button>)}
          </div>
          {info.total > 8 && <p className="finder-position" aria-live="polite">{info.selectedIndex == null ? 0 : info.selectedIndex + 1}/{info.total}</p>}
          {info.total > info.limit && <nav className="finder-pages" aria-label="Component result pages">
            <button type="button" disabled={busy || pending > 0 || info.offset === 0} onClick={() => select({ type: "page", offset: Math.max(0, info.offset - info.limit) })}>Previous</button>
            <span>{info.offset + 1}–{Math.min(info.total, info.offset + info.limit)} of {info.total}</span>
            <button type="button" disabled={busy || pending > 0 || info.offset + info.limit >= info.total} onClick={() => select({ type: "page", offset: info.offset + info.limit })}>Next</button>
          </nav>}
          {!info.total && <p className="finder-message" role="status">{info.searched ? `No component matches '${info.query}'.` : "Enter a component name and choose a match position."}</p>}
        </section>
        <aside className="finder-preview" aria-label="Selected component preview">
          {info.basicKind ? <svg viewBox={paletteViewBox(info.basicKind)} aria-label={info.basicKind}><SymbolBody kind={info.basicKind} /></svg>
            : info.preview ? <SymbolPreview part={info.preview.part} symbol={info.preview.symbol} native={false} /> : <p>Select a component to preview it.</p>}
          {pending > 0 && <p role="status">Loading selection…</p>}
          {info.reason && <p className="dialog-error" role="status">{info.reason}</p>}
        </aside>
      </div>
      {error && <p className="dialog-error" role="alert">{error}</p>}
      {status && <p className="finder-message" role="status">{status}</p>}
      <footer>
        <button type="submit" className="primary" disabled={busy || !info.position}>Search...</button>
        <button type="button" disabled={busy || pending > 0 || !info.canInsert} onClick={() => void insert()}>Insert...</button>
        <button type="button" disabled={busy} onClick={() => void run(async () => { const path = await bridge.exportFinder(current.current.session); if (path) { setStatus(`Saved component inventory: ${path}`); } })}>Save List...</button>
        <span className="toolbar-spacer" />
        <button type="button" disabled={busy || !info.helpAvailable} onClick={() => void run(bridge.finderHelp)}>Help</button>
        <button type="button" disabled={busy} onClick={() => void close()}>Close</button>
      </footer>
    </form>
  </dialog>;
}
