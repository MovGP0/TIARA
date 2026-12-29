import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { SourceCode } from "../shared/SourceCode";
import type { DebugModule } from "./types";

interface Props {
  unit: DebugModule;
  selected: { line: number };
  current?: { line: number; column: number };
  breaks: Set<number>;
  select: (line: number) => void;
  toggle: (line: number) => void;
}

export function SourcePane({ unit, selected, current, breaks, select, toggle }: Props)
{
  const { line } = selected;
  const rows = useMemo(() => unit.source.split(/\r\n?|\n/), [unit]);
  const executable = useMemo(() => new Set(unit.statements.map(s => s.line)), [unit]);
  const view = useRef<HTMLDivElement>(null);
  const source = useRef<HTMLPreElement>(null);
  const marker = useRef<HTMLSpanElement>(null);
  const reveal = useRef(false);
  const [range, setRange] = useState({ start: 0, count: 40 });
  // A file can contain hundreds of thousands of blank lines. Only mount
  // controls in and around the viewport, without fragmenting the source text.
  function measure() {
    const pane = view.current!;
    const height = parseFloat(getComputedStyle(source.current!).lineHeight);
    setRange({ start: Math.max(0, Math.floor(pane.scrollTop / height) - 5), count: Math.ceil(pane.clientHeight / height) + 10 });
  }
  // The dialog must be open before its child scroll container can be measured.
  useEffect(() => {
    const observer = new ResizeObserver(measure);
    observer.observe(view.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const pane = view.current!;
    const height = parseFloat(getComputedStyle(source.current!).lineHeight);
    const top = (line - 1) * height;
    if (top < pane.scrollTop || top + height + 20 > pane.scrollTop + pane.clientHeight)
      pane.scrollTop = Math.max(0, top - pane.clientHeight / 3);
    reveal.current = line === current?.line;
    measure();
  }, [unit, selected, current]);
  useLayoutEffect(() => {
    if (reveal.current && marker.current) {
      marker.current.scrollIntoView({ block: "nearest", inline: "nearest" });
      reveal.current = false;
    }
  }, [range, current]);
  // The compiler counts Unicode scalar values, not UTF-16 code units. Let the
  // browser measure the exact prefix, including tabs and wide characters.
  const prefix = useMemo(() => current && Array.from(rows[current.line - 1] ?? "").slice(0, current.column - 1).join(""), [current, rows]);
  return <div ref={view} className="hdl-source" role="region" aria-label="Source code" tabIndex={0} onScroll={measure} onKeyDown={event => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      select(Math.max(1, Math.min(rows.length, line + (event.key === "ArrowDown" ? 1 : -1))));
    }
  }}>
    <div className="hdl-sheet">
      <div className="hdl-lines" style={{ height: rows.length + "lh", paddingTop: Math.min(range.start, rows.length) + "lh" }}>
      {rows.slice(range.start, range.start + range.count).map((_, i) => {
        const n = range.start + i + 1;
        const enabled = executable.has(n);
        const stopped = current?.line === n;
        return <div key={n} className="hdl-row" data-selected={n === line}
          data-break={breaks.has(n)} aria-current={stopped ? "step" : undefined}>
          <button type="button" className="hdl-gutter" disabled={!enabled} aria-pressed={breaks.has(n)}
            aria-label={`Toggle breakpoint at line ${n}`} title={enabled ? "Toggle breakpoint" : "No executable statement"}
            onClick={() => { select(n); toggle(n); }}>
            <span>{stopped ? "▶" : ""}</span><span>{breaks.has(n) ? "●" : enabled ? "○" : ""}</span>{n}
          </button>
          {stopped && <span className="hdl-offset" aria-hidden="true"><span style={{ visibility: "hidden" }}>{prefix}</span><span ref={marker} /></span>}
        </div>;
      })}
      </div>
      <SourceCode ref={source} language={unit.language} onClick={event => {
        const rect = event.currentTarget.getBoundingClientRect();
        const height = parseFloat(getComputedStyle(event.currentTarget).lineHeight);
        select(Math.max(1, Math.min(rows.length, 1 + Math.floor((event.clientY - rect.top) / height))));
      }}>{unit.source}</SourceCode>
    </div>
  </div>;
}
