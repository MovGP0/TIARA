import { useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { trapFocus, useModal } from "../shared/modal";
import { Inspector, type Location } from "./Inspector";
import { SourcePane } from "./SourcePane";
import { formatTime, indexChanges, type DebugTrace } from "./types";
import "./debugger.css";

interface Props { trace: DebugTrace; onClose: () => void }

const same = (left: Location, right: Location) => left.module === right.module && left.line === right.line;

export function HdlDebugger({ trace, onClose }: Props)
{
  const { modules, events } = trace;
  const ref = useModal(".hdl-run:enabled");
  const title = useId();
  const grab = useRef({ x: 0, y: 0 });
  const [index, setIndex] = useState(0);
  const [breaks, setBreaks] = useState<Location[]>([]);
  const [newStop, setNewStop] = useState(false);
  const event = events[index];
  const unit = event && modules[event.module];
  const statement = unit?.statements[event.statement];
  const [selected, select] = useState<Location>({ module: event?.module ?? 0, line: statement?.line ?? 1 });
  const shown = modules[selected.module];
  const stops = useMemo(() => {
    const lines = modules.map(() => new Set<number>());
    for (const point of breaks) lines[point.module].add(point.line);
    return lines;
  }, [modules, breaks]);
  const values = useMemo(() => indexChanges(trace.changes), [trace.changes]);
  const target = unit?.signals.find(signal => signal.net === statement.net && signal.kind !== "input");
  const canBreak = shown?.statements.some(item => item.line === selected.line);
  const paused = event && stops[event.module].has(statement.line) && !newStop;
  const time = formatTime(event?.timePs ?? trace.endPs);
  useLayoutEffect(() => {
    // At completion the focused Run/Step button becomes disabled.
    if (!event) ref.current?.querySelector<HTMLButtonElement>(".hdl-restart")?.focus();
  }, [event]);

  function toggle(location: Location)
  {
    const remove = stops[location.module].has(location.line);
    setBreaks(remove ? breaks.filter(item => !same(item, location)) : [...breaks, location]);
    if (event && same({ module: event.module, line: statement.line }, location)) setNewStop(!remove);
  }
  function seek(next: number)
  {
    const item = events[next];
    setIndex(next);
    setNewStop(false);
    if (item) select({ module: item.module, line: modules[item.module].statements[item.statement].line });
  }
  function run()
  {
    let next = newStop ? index : index + 1;
    while (next < events.length && breaks.length) {
      const item = events[next];
      if (stops[item.module].has(modules[item.module].statements[item.statement].line)) break;
      next++;
    }
    seek(breaks.length ? next : events.length);
  }
  function shortcut(e: KeyboardEvent<HTMLDialogElement>)
  {
    e.stopPropagation();
    trapFocus(e, e.currentTarget);
    if (e.ctrlKey || e.metaKey || e.altKey || e.nativeEvent.isComposing) return;
    if (!["F5", "F9", "F10", "F11"].includes(e.key)) return;
    e.preventDefault();
    if (e.key === "F9") { if (canBreak && !e.repeat) toggle(selected); }
    else if (e.key === "F5" && e.shiftKey) seek(0);
    else if (event) {
      if (e.key === "F5") run();
      else seek(index + 1); // The supported concurrent assignments have no subprogram calls.
    }
  }
  function move(x: number, y: number)
  {
    const box = ref.current!;
    box.style.margin = "0";
    box.style.left = Math.max(0, Math.min(window.innerWidth - box.offsetWidth, x)) + "px";
    box.style.top = Math.max(0, Math.min(window.innerHeight - box.offsetHeight, y)) + "px";
  }
  useLayoutEffect(() => {
    const box = ref.current!;
    const resize = () => { if (box.style.left) move(box.offsetLeft, box.offsetTop); };
    const observer = new ResizeObserver(resize);
    observer.observe(box);
    window.addEventListener("resize", resize);
    return () => { observer.disconnect(); window.removeEventListener("resize", resize); };
  }, []);
  useLayoutEffect(() => {
    ref.current?.querySelector('.hdl-units [aria-pressed="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [selected.module]);

  return <dialog ref={ref} className="workbench-dialog hdl-debugger" aria-modal="true" tabIndex={-1}
    aria-labelledby={title} onCancel={e => { e.preventDefault(); onClose(); }} onKeyDown={shortcut}>
    <header onPointerDown={e => {
      if (e.button || (e.target as Element).closest("button")) return;
      const bounds = ref.current!.getBoundingClientRect();
      grab.current = { x: e.clientX - bounds.left, y: e.clientY - bounds.top };
      e.currentTarget.setPointerCapture(e.pointerId);
    }} onPointerMove={e => {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) move(e.clientX - grab.current.x, e.clientY - grab.current.y);
    }}>
      <h2 id={title}>HDL Debugger</h2>
      <span>Recorded trace · {trace.ideal ? "Ideal" : "Timed"} · {formatTime(trace.endPs)}</span>
      <button aria-label="Close HDL Debugger" onClick={onClose}>×</button>
    </header>
    <div className="hdl-controls">
      <button className="hdl-run primary" aria-label="Run" disabled={!event} onClick={run}>▶ Run <kbd>F5</kbd></button>
      <button aria-label="Step" disabled={!event} onClick={() => seek(index + 1)}>Step <kbd>F11</kbd></button>
      <button aria-label="Step Over" disabled={!event} title="One source statement. These assignments have no subprogram calls."
        onClick={() => seek(index + 1)}>Step Over <kbd>F10</kbd></button>
      <button className="hdl-restart" aria-label="Restart" onClick={() => seek(0)} disabled={!events.length}>Restart <kbd>Shift F5</kbd></button>
      <button aria-label="Toggle Breakpoint" disabled={!canBreak} onClick={() => toggle(selected)}
        aria-pressed={stops[selected.module]?.has(selected.line)}>Toggle Breakpoint <kbd>F9</kbd></button>
    </div>
    <div className="hdl-status" role="status">
      <strong>{paused ? "Breakpoint" : event ? "Paused" : "Complete"}</strong>
      <b>{time}{event && ` · Δ ${event.delta}`}</b>
      {event ? <>
        <button onClick={() => seek(index)} title="Show current statement">{unit.path} · Line {statement.line}, col {statement.column}</button>
        <code>{target?.name ?? `Net ${statement.net}`} ← {event.value}</code>
        <span>{event.duePs == null ? "No new edge" : `Scheduled at ${formatTime(event.duePs)}`}</span>
      </> : <span>Final signal values</span>}
    </div>
    {shown && <div className="hdl-body">
      <div className="hdl-program">
        <div className="hdl-tabs hdl-units" role="group" aria-label="Source modules">
          {modules.map((m, i) => <button key={i} aria-pressed={selected.module === i} onClick={() => select({ module: i,
            line: event?.module === i ? statement.line : m.statements[0]?.line ?? 1 })}>
            {m.path} · {m.name}{m.language === "vhdl" ? ".vhd" : ".v"}
          </button>)}
        </div>
        <SourcePane unit={shown} selected={selected} current={event?.module === selected.module ? statement : undefined}
          breaks={stops[selected.module]} select={line => select({ ...selected, line })} toggle={line => toggle({ ...selected, line })} />
      </div>
      <Inspector modules={modules} breaks={breaks} selected={selected} toggle={toggle} select={select}
        valueOfNet={net => values(net, event?.cursor ?? trace.changes.length)} />
    </div>}
    <footer>
      <span>Statement {Math.min(index + 1, events.length)} of {events.length}</span>
      <progress value={index} max={Math.max(1, events.length)} aria-label="Statements executed" />
      <span>{event ? "Values before execution" : "Trace complete"}</span>
      <button onClick={onClose}>Close</button>
    </footer>
  </dialog>;
}
