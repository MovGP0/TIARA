import type { WindowDestination } from "./toolBus";
import { destinations, WindowMenu } from "./WindowMenu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { DetachedPanel } from "./DetachedPanel";
import { DetachedPython } from "../python-shell/DetachedPython";
import { CircuitPane } from "./CircuitPane";
import { useTheme } from "../workbenchTheme";
import { DockTab } from "./DockTab";
import { useEffect, useLayoutEffect, useRef, useState, useEffectEvent } from "react";
import { dockOpen, dockDone, watchDock } from "./ipc";
import { toolBus as bus, type WindowLayout } from "./toolBus";
import { display, project } from "./toolView";

export function WindowHost({ id, layout, current, returned, report, move, select }: {
  id: string; layout: WindowLayout; current: boolean; returned: (id: string, failed?: boolean) => void; report: (reason: string) => void;
  move: (session: string, destination: WindowDestination) => void; select: (session: string) => void;
})
{
  const owner = useRef(current);
  const state = useRef(layout);
  const host = useRef<ReturnType<typeof project> | undefined>(undefined);
  const refresh = useRef<() => void>(undefined);
  const change = useEffectEvent((session: string, destination?: WindowDestination) => {
    if (!layout.tabs.some(tab => tab.session === session)) { return; }
    if (destination === undefined) { select(session); }
    else if (session === layout.session && destinations(layout.windows, id).some(w => w.destination.kind === destination.kind &&
      (destination.kind !== "window" || w.id === destination.id))) {
      move(session, destination);
    }
  });
  const signature = JSON.stringify(layout);
  useLayoutEffect(() => {
    owner.current = current;
    state.current = layout;
    refresh.current?.();
  }, [current, signature]);
  useLayoutEffect(() => {
    const root = document.getElementById(id.startsWith("editor-") ? layout.session + "-editor" : "tool-" + layout.session);
    if (!root) { return; }
    host.current = project(root);
    const mutations = new MutationObserver(() => refresh.current?.());
    mutations.observe(root, { subtree: true, attributes: true, childList: true, characterData: true });
    return () => { mutations.disconnect(); host.current?.stop(); host.current = undefined; };
  }, [layout.session]);
  useEffect(() => {
    let stopped = false;
    let connected = false;
    let sending = false;
    let dirty = false;
    let timer: number | undefined;
    function fail(reason: unknown) {
      if (!stopped) { returned(id, true); report(String(reason)); }
    }
    function publish(initial = false) {
      if (!id || stopped || !connected) { return; }
      if (sending) { dirty = true; return; }
      sending = true;
      const view = { ...state.current, ...(owner.current && host.current ? host.current.snapshot() : { title: "Instrument", paused: true, nodes: [] }) };
      void bus.send(id, { type: id.startsWith("editor-") ? "DocumentUpdatedEvent" : initial ? "InstrumentSnapshotResponse" : "InstrumentUpdatedEvent", view })
        .catch(fail).finally(() => {
          sending = false;
          if (dirty) { dirty = false; schedule(); }
        });
    }
    function schedule() {
      if (!connected || stopped || timer !== undefined) { return; }
      timer = window.setTimeout(() => { timer = undefined; publish(); }, 40);
    }
    refresh.current = schedule;
    const unwatch = watchDock("return", key => { if (key === id && !stopped) { returned(id); } }, fail);
    const subscription = bus.subscribe(id, message => {
      if (stopped) { return; }
      switch (message.type) {
        case "InstrumentSnapshotQuery": connected = true; publish(true); break;
        case "InstrumentControlCommand":
          if (connected && owner.current && message.control.session === state.current.session) { host.current?.control(message.control); schedule(); }
          break;
        case "RedockInstrumentCommand": change(state.current.session, { kind: "main" }); break;
        case "MoveWindowTabCommand": change(message.session, message.destination); break;
        case "SelectWindowTabCommand": change(message.session); break;
      }
    });
    const opened = subscription.then(async () => { if (!stopped) { await dockOpen(id); } }).catch(fail);
    const timeout = window.setTimeout(() => {
      if (!connected) { fail("The detached window did not connect."); }
    }, 15000);
    return () => {
      stopped = true;
      refresh.current = undefined;
      window.clearTimeout(timer);
      window.clearTimeout(timeout);
      unwatch?.();
      void subscription.then(stop => stop()).catch(() => {});
      void opened.then(() => dockDone(id)).catch(reason => report(String(reason)));
    };
  }, [id, returned, report]);
  return null;
}

export function DetachedTabWindow({ id }: { id: string })
{
  const editor = id.startsWith("editor-");
  const [revision, refresh] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const [layout, setLayout] = useState<WindowLayout>();
  const [title, setTitle] = useState("Connecting…");
  const [error, report] = useState("");
  useEffect(() => {
    if (!root.current) { return; }
    let stopped = false;
    let session = "";
    const render = () => display(root.current!, control => {
      void bus.send(id, { type: "InstrumentControlCommand", control: { ...control, session } }).catch(reason => report(String(reason)));
    });
    let view = render();
    const subscription = bus.subscribe(id, message => {
      if (stopped || (message.type !== "DocumentUpdatedEvent" && message.type !== "InstrumentSnapshotResponse" && message.type !== "InstrumentUpdatedEvent")) { return; }
      if (session !== message.view.session) {
        session = message.view.session;
        view.stop();
        root.current?.replaceChildren();
        view = render();
      }
      const { tabs, windows } = message.view;
      setLayout({ session, tabs, windows, channel: message.view.channel });
      setTitle(message.view.paused ? "Paused · Select the source circuit to resume" : message.view.title);
      view.update(message.view);
    });
    void subscription.then(() => bus.send(id, { type: "InstrumentSnapshotQuery" })).catch(reason => report(String(reason)));
    return () => { stopped = true; view.stop(); void subscription.then(stop => stop()).catch(() => {}); };
  }, [id]);
  useEffect(() => editor ? watchDock("refresh", changed => {
    if (changed === layout?.session) { refresh(n => n + 1); }
  }, report) : undefined, [editor, layout?.session]);
  const pending = useRef<(() => void) | undefined>(undefined);
  function flush(action: () => void) {
    if (!layout?.channel) { action(); return; }
    pending.current = action;
    window.dispatchEvent(new Event("tiara:flush-editor"));
  }
  function move(destination: WindowDestination) {
    if (layout) { void bus.send(id, { type: "MoveWindowTabCommand", session: layout.session, destination }).catch(reason => report(String(reason))); }
  }
  const dockBack = useEffectEvent(() => {
    const action = pending.current;
    pending.current = undefined;
    if (action) { action(); } else { move({ kind: "main" }); }
  });
  const close = useEffectEvent(() => flush(() => void dockDone(id).catch(reason => report(String(reason)))));
  useEffect(() => {
    if (!layout?.channel) { return; }
    const listener = getCurrentWindow().onCloseRequested(event => { event.preventDefault(); close(); });
    void listener.catch(reason => report(String(reason)));
    return () => { void listener.then(stop => stop()).catch(() => {}); };
  }, [layout?.channel]);
  const circuit = editor && layout?.session.startsWith("document-");
  return <main data-theme={useTheme()} className={"workbench detached-instrument" + (editor ? " detached-editor" : "")}>
    {layout && <header>
      {editor && <strong>{layout.windows.find(w => w.id === id)?.label}</strong>}
      <div role="tablist" aria-label={editor ? "Document tabs" : "Tool tabs"}>{layout.tabs.map(tab =>
        <DockTab kind={editor ? "document" : "tool"} key={tab.session} aria-selected={layout.session === tab.session}
          onClick={() => {
            if (layout.session !== tab.session) {
              flush(() => void bus.send(id, { type: "SelectWindowTabCommand", session: tab.session }).catch(reason => report(String(reason))));
            }
          }}>
          {tab.label}
        </DockTab>)}</div>
      <WindowMenu key={layout.session} targets={destinations(layout.windows, id)}
        move={destination => flush(() => move(destination))} />
    </header>}
    {!editor && <strong>{layout?.windows.find(w => w.id === id)?.label} · {title}</strong>}
    {error && <p role="alert">{error}</p>}
    {circuit && layout && <CircuitPane id={layout.session} revision={revision} grouped />}
    {layout?.channel && layout.session === "python" && <DetachedPython token={layout.channel} onRedock={dockBack} />}
    {layout?.channel && (layout.session === "pcb" || layout.session === "gerber") &&
      <DetachedPanel key={layout.channel} id={layout.session} token={layout.channel} onReturn={dockBack} />}
    <div ref={root} hidden={!!circuit || !!layout?.channel} className={editor ? "document-view" : "instrument-view " + (layout?.session && ["library", "properties", "templates", "groups"].includes(layout.session) ? layout.session + " tool-panel" : "")} />
  </main>;
}
