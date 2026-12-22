import { useEffect, useId, useRef, useState } from "react";
import type { PointerEvent } from "react";
import type { RulesOptions, RulesReport } from "./types";

interface Props
{
  report: RulesReport;
  busy: boolean;
  helpAvailable: boolean;
  onRecheck: () => Promise<void>;
  onOptions: (options: RulesOptions) => Promise<void>;
  onSelect: (index: number) => Promise<void>;
  onFocusSheet: () => void;
  onHelp: () => Promise<void>;
  onClose: () => Promise<void>;
}

export function ElectricalRulesWindow({ report, busy, helpAvailable, onRecheck, onOptions, onSelect, onFocusSheet, onHelp, onClose }: Props)
{
  const ref = useRef<HTMLElement>(null);
  const title = useId();
  const [error, setError] = useState("");
  const [selected, setSelected] = useState<number | null>(null);
  const [position, setPosition] = useState(() => ({ x: Math.max(12, window.innerWidth - 600), y: Math.max(12, window.innerHeight - 540) }));
  const drag = useRef<{ pointer: number; x: number; y: number } | null>(null);
  useEffect(() => { setSelected(null); }, [report.session]);
  useEffect(() => { ref.current?.querySelector<HTMLButtonElement>("[data-erc-result]:not(:disabled)")?.focus(); }, []);
  function run(action: () => Promise<void>)
  {
    setError("");
    void action().catch((reason) => setError(String(reason)));
  }
  function move(x: number, y: number)
  {
    const box = ref.current?.getBoundingClientRect();
    setPosition({ x: Math.max(0, Math.min(window.innerWidth - (box?.width ?? 560), x)),
      y: Math.max(0, Math.min(window.innerHeight - (box?.height ?? 400), y)) });
  }
  function startMove(event: PointerEvent<HTMLElement>)
  {
    if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault(); event.currentTarget.focus();
    drag.current = { pointer: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  return <section ref={ref} className="rules-window island" role="dialog" aria-modal="false" aria-labelledby={title} tabIndex={-1}
    style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (event.key === "Escape") { event.preventDefault(); if (!busy) { run(onClose); } }
      if ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase())) { event.preventDefault(); }
    }}>
    <header className="rules-window-heading" tabIndex={0} aria-label="Move Electric Rules Check" onPointerDown={startMove}
      onPointerMove={(event) => { if (drag.current?.pointer === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); } }}
      onPointerUp={(event) => { if (drag.current?.pointer === event.pointerId) { drag.current = null; event.currentTarget.releasePointerCapture(event.pointerId); } }}
      onPointerCancel={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}
      onKeyDown={(event) =>
      {
        if (event.target !== event.currentTarget) { return; }
        const delta = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
        if (delta) { event.preventDefault(); move(position.x + delta[0], position.y + delta[1]); }
      }}>
      <h2 id={title}>Electric Rules Check</h2><button type="button" aria-label="Close Electric Rules Check" disabled={busy} onClick={() => run(onClose)}>×</button>
    </header>
    <p className="rules-summary" role="status">{report.summary}</p>
    <ol className="rules-results" aria-label="Electrical rules results">
      {report.rows.map((row, index) => <li key={`${report.session}:${index}`} data-rule-kind={row.kind}>
        <button type="button" data-erc-result disabled={busy || !row.ids.length} aria-pressed={selected === index}
          onClick={() => { setSelected(index); run(() => onSelect(index)); }} onDoubleClick={onFocusSheet}>{row.message}</button>
      </li>)}
    </ol>
    {report.hasIssues && <p className="rules-instruction">Click an error or warning to highlight its schematic targets.</p>}
    <fieldset disabled={busy} className="rules-options">
      <label><input type="checkbox" checked={report.options.automatic} onChange={(event) => run(() => onOptions({ ...report.options, automatic: event.target.checked }))} />Automatic ERC</label>
      <label><input type="checkbox" checked={report.options.showWarnings} disabled={!report.options.automatic}
        onChange={(event) => run(() => onOptions({ ...report.options, showWarnings: event.target.checked }))} />Show on Warnings</label>
      <label><input type="checkbox" checked={report.options.recurse} onChange={(event) => run(() => onOptions({ ...report.options, recurse: event.target.checked }))} />Multi-level ERC</label>
    </fieldset>
    {error && <p className="dialog-error" role="alert">{error}</p>}
    <footer><button type="button" disabled={busy} onClick={() => run(onRecheck)}>Re-check</button>
      <button type="button" disabled={busy || !helpAvailable} onClick={() => run(onHelp)}>Help</button>
      <button type="button" disabled={busy} onClick={onFocusSheet}>Focus schematic</button>
      <span className="toolbar-spacer" /><button type="button" disabled={busy} onClick={() => run(onClose)}>Close</button></footer>
  </section>;
}
