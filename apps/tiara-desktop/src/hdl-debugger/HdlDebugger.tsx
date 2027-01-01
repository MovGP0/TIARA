import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { Rsx } from "../instruments/Rsx";
import { trapFocus, useModal } from "../shared/modal";
import { SourcePane } from "./SourcePane";
import type { DebugTrace } from "./types";
import "./debugger.css";

interface Props { trace: DebugTrace; onClose: () => void }
interface Location { module: number; line: number }
type PlaybackCommand =
  | { type: "RunCommand" | "StepCommand" | "RestartCommand" | "ToggleCommand" }
  | { type: "SelectEvent"; point: Location };
interface SourceResponse {
  type: "SourceResponse";
  selected: Location;
  statement: number | null;
  breaks: number[];
  complete: boolean;
  acknowledged: number;
}
type DebugCommand = SourceResponse | { type: "CloseCommand" | "FocusPickerCommand" };

export function HdlDebugger({ trace, onClose }: Props)
{
  const ref = useModal(".hdl-run:enabled");
  const title = useId();
  const grab = useRef({ x: 0, y: 0 });
  const [source, show] = useState<SourceResponse>();
  const unit = source && trace.modules[source.selected.module];

  // React can batch the gutter's select and toggle callbacks. Retain both
  // events until playback has applied the entire sequence in order.
  const next = useRef(0);
  const [events, queue] = useState<{ id: number; command: PlaybackCommand }[]>([]);
  function submit(command: PlaybackCommand) {
    const id = ++next.current;
    queue(pending => [...pending, { id, command }]);
  }
  function dispatch(command: DebugCommand) {
    switch (command.type) {
      case "SourceResponse":
        show(command);
        queue(pending => pending.length ? pending.filter(item => item.id > command.acknowledged) : pending);
        return;
      case "FocusPickerCommand": return ref.current?.querySelector("select")?.focus();
      case "CloseCommand": return onClose();
    }
  }

  useLayoutEffect(() => {
    if (source?.complete === undefined) { ref.current?.focus(); }
    else if (source.complete) { ref.current?.querySelector<HTMLButtonElement>(".hdl-restart:enabled")?.focus(); }
    else if (ref.current === document.activeElement) { ref.current?.querySelector<HTMLButtonElement>(".hdl-run")?.focus(); }
  }, [source?.complete]);
  useLayoutEffect(() => {
    ref.current?.querySelector('.hdl-units [aria-pressed="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [source?.selected.module]);

  function shortcut(event: KeyboardEvent<HTMLDialogElement>) {
    event.stopPropagation();
    trapFocus(event, event.currentTarget);
    if (event.ctrlKey || event.metaKey || event.altKey || event.nativeEvent.isComposing) { return; }
    if (!["F5", "F9", "F10", "F11"].includes(event.key)) { return; }
    event.preventDefault();
    if (event.key === "F9") {
      if (!event.repeat) { submit({ type: "ToggleCommand" }); }
    } else if (event.key === "F5" && event.shiftKey) { submit({ type: "RestartCommand" }); }
    else if (!source?.complete) { submit({ type: event.key === "F5" ? "RunCommand" : "StepCommand" }); }
  }
  function move(x: number, y: number) {
    const box = ref.current!;
    box.style.margin = "0";
    box.style.left = Math.max(0, Math.min(window.innerWidth - box.offsetWidth, x)) + "px";
    box.style.top = Math.max(0, Math.min(window.innerHeight - box.offsetHeight, y)) + "px";
  }
  useLayoutEffect(() => {
    const box = ref.current!;
    const resize = () => { if (box.style.left) { move(box.offsetLeft, box.offsetTop); } };
    const observer = new ResizeObserver(resize);
    observer.observe(box);
    window.addEventListener("resize", resize);
    return () => { observer.disconnect(); window.removeEventListener("resize", resize); };
  }, []);

  return <dialog ref={ref} className="workbench-dialog hdl-debugger" aria-modal="true" tabIndex={-1}
    aria-labelledby={title} onCancel={event => { event.preventDefault(); onClose(); }} onKeyDown={shortcut}
    onPointerDown={event => {
      const target = event.target as Element;
      const header = target.closest("header");
      if (event.button || !header || target.closest("button")) { return; }
      const bounds = event.currentTarget.getBoundingClientRect();
      grab.current = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
      header.setPointerCapture(event.pointerId);
    }}
    onPointerMove={event => {
      if (event.currentTarget.querySelector("header")?.hasPointerCapture(event.pointerId)) {
        move(event.clientX - grab.current.x, event.clientY - grab.current.y);
      }
    }}>
    <Rsx view="HdlDebugger" send={dispatch} snapshot={{ title, trace: source ? undefined : trace, events }} slots={{
      source: source && unit && <SourcePane unit={unit} selected={source.selected}
        current={source.statement === null ? undefined : unit.statements[source.statement]}
        breaks={new Set(source.breaks)}
        select={line => submit({ type: "SelectEvent", point: { module: source.selected.module, line } })}
        toggle={() => submit({ type: "ToggleCommand" })} />,
    }} />
  </dialog>;
}
