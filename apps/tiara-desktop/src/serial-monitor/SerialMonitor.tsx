import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { serialMonitor } from "../bridge";
import { SequenceDialog } from "./SequenceDialog";
import { Rsx } from "../instruments/Rsx";
import type { Action, MonitorInfo, Sequence } from "./types";
import "./serial-monitor.css";

const transcriptLimit = 256 * 1024;

function headingPosition(left: number, top: number, pane: HTMLElement | null)
{
  const { width, height } = pane?.getBoundingClientRect() ?? { width: 560, height: 480 };
  return {
    left: Math.max(0, Math.min(window.innerWidth - width, left)),
    top: Math.max(0, Math.min(window.innerHeight - height, top)),
  };
}

type Request = Exclude<Action, { type: "poll" | "sequence" }>;
type Command =
  | { type: "MountedEvent" | "CloseCommand" | "EditCommand" | "ClearCommand" }
  | { type: "RunCommand"; action: Request };

interface Props { info: MonitorInfo; onProjectChange: () => Promise<void>; onClose: () => void }

export function SerialMonitor({ info, onProjectChange, onClose }: Props)
{
  const title = useId();
  const host = useRef<HTMLDivElement>(null);
  const [pane, setPane] = useState<HTMLElement | null>(null);
  const position = useRef(headingPosition(window.innerWidth - 608, 88, null));
  const drag = useRef({ x: 0, y: 0 });
  const [sent, acknowledge] = useState(0);
  const [editing, setEditing] = useState(false);
  const [sequence, setSequence] = useState(info.sequence);
  const [received, setReceived] = useState("");
  const [connected, setConnected] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const polling = useRef<Promise<void> | null>(null);
  const pending = useRef(false);
  const mounted = useRef(true);
  const online = useRef(false);

  function move(left: number, top: number)
  {
    if (!pane) { return; }
    position.current = headingPosition(left, top, pane);
    pane.style.left = position.current.left + "px";
    pane.style.top = position.current.top + "px";
  }

  useLayoutEffect(() => {
    if (!pane) { return; }
    const fit = () => move(position.current.left, position.current.top);
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(pane);
    window.addEventListener("resize", fit);
    pane.focus();
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [pane]);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  useLayoutEffect(() => {
    if (!pane) { return; }
    const frame = requestAnimationFrame(() => {
      const output = pane.querySelector("textarea");
      if (output) { output.scrollTop = output.scrollHeight; }
    });
    return () => cancelAnimationFrame(frame);
  }, [received, pane]);

  function connection(value: boolean)
  {
    online.current = value;
    setConnected(value);
  }

  useEffect(() => {
    if (!connected || editing) { return; }
    const timer = window.setInterval(() => {
      if (!online.current || pending.current || polling.current) { return; }
      polling.current = serialMonitor.action(info.session, { type: "poll" }).then(reply => {
        if (reply.received) { setReceived(prev => (prev + reply.received).slice(-transcriptLimit)); }
        if (!reply.connected || reply.issue) {
          connection(false);
          setError(reply.issue ?? "Serial connection lost. Connect again to resume.");
        }
      }).catch(reason => {
        connection(false);
        setError(String(reason));
      }).finally(() => { polling.current = null; });
    }, 150);
    return () => window.clearInterval(timer);
  }, [connected, editing, info.session]);

  // A click can arrive while a poll owns the session. Wait for that reply
  // before making any more requests, including opening the file picker.
  async function run(action: Request | "edit")
  {
    if (pending.current) { return; }
    pending.current = true;
    setBusy(true); setError("");
    try {
      await polling.current;
      if (!mounted.current) { return; }
      if (action === "edit") { setEditing(true); return; }
      if (action.type !== "connect" && !online.current) { return; }
      const reply = await serialMonitor.action(info.session, action);
      connection(reply.connected && !reply.issue);
      if (reply.issue) { setError(reply.issue); return; }
      if (action.type === "disconnect") { return; }
      if (!reply.connected) { setError("Connection unavailable. Check the circuit and reconnect."); return; }
      if (action.type === "send") { acknowledge(previous => previous + 1); }
      if (action.type !== "advance") { document.getElementById(title + "-tx")?.focus(); }
    }
    catch (reason) { setError(String(reason)); }
    finally { pending.current = false; setBusy(false); }
  }

  async function apply(value: Sequence)
  {
    const reply = await serialMonitor.action(info.session, { type: "sequence", sequence: value });
    connection(reply.connected && !reply.issue);
    if (reply.issue) { throw reply.issue; }
    setSequence(value);
    try { await onProjectChange(); }
    catch (reason) { setError("Sequence applied, but refreshing the sheet failed. " + String(reason)); }
  }

  function dispatch(command: Command)
  {
    switch (command.type) {
      case "MountedEvent": return setPane(host.current?.querySelector<HTMLElement>(".serial-monitor") ?? null);
      case "CloseCommand": return onClose();
      case "EditCommand": return run("edit");
      case "ClearCommand": return setReceived("");
      case "RunCommand": return run(command.action);
    }
  }

  return <div ref={host} style={{ display: "contents" }}
    onKeyDown={event => {
      event.stopPropagation();
      if (event.key === "Escape" && !pending.current) { event.preventDefault(); onClose(); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "s", "o"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
      if (event.key === "Enter" && (event.repeat || event.nativeEvent.isComposing)
        && (event.target as Element).id === title + "-tx") { event.preventDefault(); }
      if (event.target !== pane?.querySelector("header")) { return; }
      const offset = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
      if (!offset) { return; }
      event.preventDefault();
      move(position.current.left + offset[0], position.current.top + offset[1]);
    }}
    onPointerDown={event => {
      const target = event.target as Element;
      const header = pane?.querySelector("header");
      if (event.button !== 0 || !event.isPrimary || !header?.contains(target) || target.closest("button")) { return; }
      event.preventDefault();
      header.focus();
      drag.current = { x: event.clientX - position.current.left, y: event.clientY - position.current.top };
      header.setPointerCapture(event.pointerId);
    }}
    onPointerMove={event => {
      if (pane?.querySelector("header")?.hasPointerCapture(event.pointerId)) {
        move(event.clientX - drag.current.x, event.clientY - drag.current.y);
      }
    }}>
    <Rsx view="SerialMonitor" send={dispatch} snapshot={{
      title, inputs: info.inputs, outputs: info.outputs, issue: info.issue, sequenceIssue: info.sequenceIssue,
      enabled: sequence.enabled, connected, busy, error, received, sent,
    }} slots={{
      sequence: editing && <SequenceDialog session={info.session} initial={sequence} onApply={apply} onClose={() => setEditing(false)} />,
    }} />
  </div>;
}
