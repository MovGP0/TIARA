import { Rsx } from "../instruments/Rsx";
import { useEffect, useRef, useState } from "react";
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
  return <Viewport key={unit.path} unit={unit} selected={selected} current={current}
    breaks={breaks} select={select} toggle={toggle} />;
}

type SourceCommand = { type: "ToggleCommand"; line: number }
  | { type: "ViewportResponse"; lines: number; measurement: number };

function Viewport({ unit, selected, current, breaks, select, toggle }: Props)
{
  const { line } = selected;
  const [lines, setLines] = useState(0);
  const measurement = useRef(0);
  const view = useRef<HTMLDivElement>(null);
  const source = useRef<HTMLPreElement>(null);
  const reveal = useRef(false);
  const [range, setRange] = useState({ start: 0, count: 40, measurement: 0 });
  // A file can contain hundreds of thousands of blank lines. Only mount
  // controls in and around the viewport, without fragmenting the source text.
  function measure() {
    const pane = view.current!;
    const height = parseFloat(getComputedStyle(source.current!).lineHeight);
    setRange({ measurement: ++measurement.current, start: Math.max(0, Math.floor(pane.scrollTop / height) - 5), count: Math.ceil(pane.clientHeight / height) + 10 });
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
  function dispatch(command: SourceCommand) {
    if (command.type === "ToggleCommand") {
      select(command.line);
      toggle(command.line);
      return;
    }
    setLines(command.lines);
    if (reveal.current && command.measurement === measurement.current) {
      view.current?.querySelector(".hdl-offset span:last-child")?.scrollIntoView({ block: "nearest", inline: "nearest" });
      reveal.current = false;
    }
  }
  return <div ref={view} className="hdl-source" role="region" aria-label="Source code" tabIndex={0} onScroll={measure} onKeyDown={event => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      select(Math.max(1, Math.min(lines, line + (event.key === "ArrowDown" ? 1 : -1))));
    }
  }}>
    <div className="hdl-sheet">
      <Rsx view="HdlSourcePane" send={dispatch} snapshot={{
        unit: lines ? undefined : { source: unit.source, statements: unit.statements },
        line, current, breaks: [...breaks], ...range,
      }} />
      <SourceCode ref={source} language={unit.language} onClick={event => {
        const rect = event.currentTarget.getBoundingClientRect();
        const height = parseFloat(getComputedStyle(event.currentTarget).lineHeight);
        select(Math.max(1, Math.min(lines, 1 + Math.floor((event.clientY - rect.top) / height))));
      }}>{unit.source}</SourceCode>
    </div>
  </div>;
}
