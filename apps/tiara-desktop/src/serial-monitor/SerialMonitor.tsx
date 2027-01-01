import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { serialMonitor } from "../bridge";
import { SequenceDialog } from "./SequenceDialog";
import { Rsx } from "../instruments/Rsx";
import type { Action, MonitorInfo, Sequence } from "./types";
import "./serial-monitor.css";

import { SerialMonitorSession } from "../wasm.ts";

interface Snapshot {
  editing: boolean;
  sequence: Sequence;
  connected: boolean;
  busy: boolean;
  received: string;
  sent: number;
  error: string;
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
  const [session] = useState(() => new SerialMonitorSession(JSON.stringify(info.sequence)));
  const [view, setView] = useState<Snapshot>(() => JSON.parse(session.snapshot()));
  const { sequence, editing, ...status } = view;
  const polling = useRef<Promise<void> | null>(null);
  const mounted = useRef(true);
  const interval = session.interval();

  function publish()
  {
    if (mounted.current) { setView(JSON.parse(session.snapshot())); }
  }

  useLayoutEffect(() => {
    if (!pane) { return; }
    const fit = () => session.fit(pane);
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(pane);
    window.addEventListener("resize", fit);
    pane.focus();
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [pane, session]);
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
  }, [view.received, pane]);

  useEffect(() => {
    if (!interval) { return; }
    const timer = window.setInterval(() => {
      if (polling.current || !session.can_poll()) { return; }
      polling.current = serialMonitor.action(info.session, { type: "poll" }).then(reply => {
        if (session.poll(JSON.stringify(reply))) { publish(); }
      }).catch(reason => {
        session.fail_poll(String(reason));
        publish();
      }).finally(() => { polling.current = null; });
    }, interval);
    return () => window.clearInterval(timer);
  }, [interval, session, info.session]);

  // A click can arrive while a poll owns the session. Wait for that reply
  // before making any more requests, including opening the file picker.
  async function run(action: Request | "edit")
  {
    if (!session.begin(JSON.stringify(action === "edit" ? action : action.type))) { return; }
    publish();
    let failure: string | undefined;
    try {
      await polling.current;
      if (!mounted.current || !session.ready() || action === "edit") { return; }
      const reply = await serialMonitor.action(info.session, action);
      if (session.accept(JSON.stringify(reply))) { document.getElementById(title + "-tx")?.focus(); }
    }
    catch (reason) { failure = String(reason); }
    finally { session.finish(failure); publish(); }
  }

  async function apply(value: Sequence)
  {
    const reply = await serialMonitor.action(info.session, { type: "sequence", sequence: value });
    const issue = session.apply_sequence(JSON.stringify(reply), JSON.stringify(value));
    publish();
    if (issue) { throw issue; }
    try { await onProjectChange(); }
    catch (reason) { session.refresh_failed(String(reason)); publish(); }
  }

  function dispatch(command: Command)
  {
    switch (command.type) {
      case "MountedEvent": return setPane(host.current?.querySelector<HTMLElement>(".serial-monitor") ?? null);
      case "CloseCommand": return onClose();
      case "EditCommand": return run("edit");
      case "ClearCommand": session.clear_received(); return publish();
      case "RunCommand": return run(command.action);
    }
  }

  return <div ref={host} style={{ display: "contents" }}
    onKeyDown={event => {
      event.stopPropagation();
      if (pane && session.key(pane, event.nativeEvent, title)) { onClose(); }
    }}
    onPointerDown={event => { if (pane) { session.pointer_down(pane, event.nativeEvent); } }}
    onPointerMove={event => { if (pane) { session.pointer_move(pane, event.nativeEvent); } }}>
    <Rsx view="SerialMonitor" send={dispatch} snapshot={{
      title, inputs: info.inputs, outputs: info.outputs, issue: info.issue, sequenceIssue: info.sequenceIssue,
      enabled: sequence.enabled, ...status,
    }} slots={{
      sequence: editing && <SequenceDialog session={info.session} initial={sequence} onApply={apply} onClose={() => { session.close_sequence(); publish(); }} />,
    }} />
  </div>;
}
