import { Rsx } from "../instruments/Rsx";
import { useId, useRef, useState } from "react";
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
  const [position, setPosition] = useState(() => ({ x: Math.max(12, window.innerWidth - 600), y: Math.max(12, window.innerHeight - 540) }));
  const drag = useRef<{ pointer: number; x: number; y: number } | null>(null);
  type RulesCommand = { type: "Select"; index: number } | { type: "Options"; options: RulesOptions }
    | { type: "Close" | "Help" | "Recheck" | "Focus" };
  function dispatch(command: RulesCommand)
  {
    switch (command.type)
    {
      case "Select": run(() => onSelect(command.index)); break;
      case "Options": run(() => onOptions(command.options)); break;
      case "Close": run(onClose); break;
      case "Help": run(onHelp); break;
      case "Recheck": run(onRecheck); break;
      case "Focus": onFocusSheet(); break;
    }
  }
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
    const header = (event.target as Element).closest("header");
    if (!header || event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault(); header.focus();
    drag.current = { pointer: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
    header.setPointerCapture(event.pointerId);
  }
  return <section ref={ref} className="rules-window island" role="dialog" aria-modal="false" aria-labelledby={title} tabIndex={-1}
    style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (event.key === "Escape") { event.preventDefault(); if (!busy) { run(onClose); } }
      if ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase())) { event.preventDefault(); }
      if (!(event.target instanceof HTMLElement) || !event.target.matches(".rules-window-heading")) { return; }
        const delta = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
        if (delta) { event.preventDefault(); move(position.x + delta[0], position.y + delta[1]); }
    }} onPointerDown={startMove}
      onPointerMove={(event) => { if (drag.current?.pointer === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); } }}
      onPointerUp={(event) => { if (drag.current?.pointer === event.pointerId) { drag.current = null; (event.target as Element).releasePointerCapture(event.pointerId); } }}
      onPointerCancel={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}
    >
    <Rsx view="ElectricalRulesWindow" snapshot={{ title, report, busy, helpAvailable, error }} send={dispatch} />
  </section>;
}
