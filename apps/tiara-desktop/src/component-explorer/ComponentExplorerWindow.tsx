import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import type { ExplorerAction, ExplorerInfo, ExplorerReply, ExplorerRow } from "./types";
import "./component-explorer.css";

interface Props
{
  initial: ExplorerInfo;
  activation: number;
  revision: string;
  blocked: boolean;
  onAction: (action: ExplorerAction) => Promise<ExplorerReply>;
  onClose: () => void;
  onFocusSheet: () => void;
}
type Pending =
  | { type: "refresh" }
  | { type: "close" }
  | { type: "search"; query: string; next: boolean }
  | { type: "select" | "properties"; session: string; node: string };

export function ComponentExplorerWindow({ initial, activation, revision, blocked, onAction, onClose, onFocusSheet }: Props)
{
  const title = useId();
  const panel = useRef<HTMLElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const [info, setInfo] = useState(initial);
  const infoRef = useRef(initial);
  const [query, setQuery] = useState(initial.query);
  const [collapsed, setCollapsed] = useState(new Set<string>());
  const [searchFocused, setSearchFocused] = useState(false);
  const [pending, setPending] = useState(0);
  const [scrollRevision, setScrollRevision] = useState(0);
  const [error, setError] = useState("");
  const queue = useRef<Pending[]>([]);
  const running = useRef(false);
  const closing = useRef(false);
  const alive = useRef(true);
  const [position, setPosition] = useState({ x: 20, y: 90 });
  const drag = useRef<{ pointer: number; x: number; y: number } | null>(null);
  useEffect(() => { alive.current = true; return () => { alive.current = false; queue.current = []; }; }, []);
  useEffect(() => { search.current?.focus(); search.current?.select(); }, [activation]);
  useEffect(() => { push({ type: "refresh" }); }, [revision]);
  useEffect(() => { void pump(); });
  useEffect(() =>
  {
    const selected = info.rows.find((row) => row.identity === info.selected);
    if (selected) { buttons.current.get(selected.identity)?.scrollIntoView({ block: "nearest" }); }
  }, [scrollRevision, collapsed]);
  useEffect(() =>
  {
    const fit = () =>
    {
      const box = panel.current?.getBoundingClientRect();
      if (!box) { return; }
      setPosition((current) => ({ x: Math.max(0, Math.min(window.innerWidth - box.width, current.x)), y: Math.max(0, Math.min(window.innerHeight - box.height, current.y)) }));
    };
    const observer = new ResizeObserver(fit);
    if (panel.current) { observer.observe(panel.current); }
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, []);
  function push(action: Pending)
  {
    if (closing.current) { return; }
    if (action.type === "close") { closing.current = true; queue.current = []; }
    if (action.type === "refresh" && queue.current.some((entry) => entry.type === "refresh")) { return; }
    queue.current.push(action); setPending(queue.current.length + (running.current ? 1 : 0));
  }
  async function pump()
  {
    if (running.current || blocked || !queue.current.length || !alive.current) { return; }
    const next = queue.current.shift()!;
    let action: ExplorerAction;
    switch (next.type)
    {
      case "refresh": action = { type: "refresh", session: infoRef.current.session }; break;
      case "close": action = { type: "close", session: infoRef.current.session }; break;
      case "search": action = { ...next, session: infoRef.current.session }; break;
      default: action = next;
    }
    running.current = true; setError(""); setPending(queue.current.length + 1);
    try
    {
      const reply = await onAction(action);
      if (!alive.current) { return; }
      if (!reply.info) { onClose(); return; }
      infoRef.current = reply.info; setInfo(reply.info);
      const selected = reply.info.rows.find((row) => row.identity === reply.info?.selected);
      if (selected?.parent)
      {
        setCollapsed((current) =>
        {
          if (!current.has(selected.parent!)) { return current; }
          const updated = new Set(current); updated.delete(selected.parent!); return updated;
        });
      }
      if (reply.document) { setScrollRevision((current) => current + 1); }
    }
    catch (reason)
    {
      if (!alive.current) { return; }
      if (next.type === "close") { onClose(); }
      else { setError(String(reason)); }
    }
    finally { running.current = false; if (alive.current) { setPending(queue.current.length); } }
  }
  function select(row: ExplorerRow, properties = false)
  {
    push({ type: properties ? "properties" : "select", session: info.session, node: row.node });
  }
  function toggle(identity: string)
  {
    setCollapsed((current) => { const updated = new Set(current); if (updated.has(identity)) { updated.delete(identity); } else { updated.add(identity); } return updated; });
  }
  const visible = info.rows.filter((row) => !row.parent || !collapsed.has(row.parent));
  const selected = visible.find((row) => row.identity === info.selected) ?? visible[0];
  const externalBlock = blocked && !running.current;
  function treeKey(event: KeyboardEvent<HTMLButtonElement>, row: ExplorerRow, index: number)
  {
    let target: ExplorerRow | undefined;
    if (event.key === "ArrowDown") { target = visible[Math.min(visible.length - 1, index + 1)]; }
    else if (event.key === "ArrowUp") { target = visible[Math.max(0, index - 1)]; }
    else if (event.key === "Home") { target = visible[0]; }
    else if (event.key === "End") { target = visible.at(-1); }
    else if (event.key === "ArrowLeft")
    {
      if (row.parent) { target = visible.find((entry) => entry.identity === row.parent); }
      else if (!collapsed.has(row.identity)) { toggle(row.identity); }
    }
    else if (event.key === "ArrowRight" && !row.parent)
    {
      if (collapsed.has(row.identity)) { toggle(row.identity); }
      else { target = visible.find((entry) => entry.parent === row.identity); }
    }
    else { return; }
    event.preventDefault(); target && buttons.current.get(target.identity)?.focus();
  }
  function move(x: number, y: number)
  {
    const box = panel.current?.getBoundingClientRect();
    setPosition({ x: Math.max(0, Math.min(window.innerWidth - (box?.width ?? 340), x)), y: Math.max(0, Math.min(window.innerHeight - (box?.height ?? 440), y)) });
  }
  function startMove(event: PointerEvent<HTMLElement>)
  {
    if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault(); event.currentTarget.focus(); drag.current = { pointer: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  return <section ref={panel} className="component-explorer-window island" role="dialog" aria-modal="false" aria-labelledby={title}
    style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (event.key === "Escape") { event.preventDefault(); push({ type: "close" }); }
      if (event.key === "F3") { event.preventDefault(); if (info.searchAvailable) { push({ type: "search", query, next: true }); } }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <header tabIndex={0} aria-label="Move Component Explorer" onPointerDown={startMove}
      onPointerMove={(event) => { if (drag.current?.pointer === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); } }}
      onPointerUp={(event) => { if (drag.current?.pointer === event.pointerId) { drag.current = null; event.currentTarget.releasePointerCapture(event.pointerId); } }}
      onPointerCancel={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}>
      <h2 id={title}>Component Explorer</h2><button type="button" aria-label="Close Component Explorer" onClick={() => push({ type: "close" })}>×</button>
    </header>
    <input ref={search} className="component-explorer-search" aria-label="Search circuit tree" placeholder="<Search>" value={query}
      disabled={!info.searchAvailable || closing.current} title={info.searchAvailable ? "Search by prefix; F3 finds the next match" : "Locale-aware search requires Windows"}
      onFocus={() => setSearchFocused(true)} onBlur={() => setSearchFocused(false)} onChange={(event) =>
      {
        const value = event.target.value; setQuery(value); push({ type: "search", query: value, next: false });
      }} />
    <div className={`component-explorer-tree ${searchFocused ? "search-active" : ""}`} role="tree" aria-label="Open circuits and components">
      {visible.map((row, index) => <div className={`component-explorer-row ${row.parent ? "child" : "root"}`} key={row.identity}>
        {!row.parent && info.rows.some((entry) => entry.parent === row.identity)
          ? <button type="button" className="component-explorer-toggle" tabIndex={-1} aria-label={`${collapsed.has(row.identity) ? "Expand" : "Collapse"} ${row.label}`} onClick={() => toggle(row.identity)}>{collapsed.has(row.identity) ? "▸" : "▾"}</button>
          : <span className="component-explorer-indent" />}
        <button type="button" ref={(node) => { if (node) { buttons.current.set(row.identity, node); } else { buttons.current.delete(row.identity); } }}
          role="treeitem" aria-level={row.parent ? 2 : 1} aria-expanded={!row.parent && info.rows.some((entry) => entry.parent === row.identity) ? !collapsed.has(row.identity) : undefined}
          aria-selected={info.selected === row.identity} tabIndex={selected?.identity === row.identity ? 0 : -1}
          disabled={externalBlock || closing.current} onKeyDown={(event) => treeKey(event, row, index)}
          onClick={(event) => select(row, event.detail > 1 && row.propertiesAvailable)}>{row.label}</button>
      </div>)}
    </div>
    {error && <p role="alert" className="component-explorer-error">{error}</p>}
    <footer><button type="button" disabled={externalBlock || closing.current} onClick={() => push({ type: "refresh" })}>Refresh</button>
      <button type="button" disabled={externalBlock || closing.current} onClick={onFocusSheet}>Focus schematic</button>
      <button type="button" disabled={!selected?.propertiesAvailable || externalBlock || closing.current} onClick={() => selected && select(selected, true)}>Properties</button>
      <span role="status">{pending ? "Working…" : `${info.rows.filter((row) => row.part !== null).length} components`}</span></footer>
  </section>;
}
