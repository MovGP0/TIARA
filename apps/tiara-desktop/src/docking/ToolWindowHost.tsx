import { DockTab } from "./DockTab";
import { useEffect, useLayoutEffect, useRef, useState, useEffectEvent } from "react";
import { dockOpen, dockDone, watchDock } from "./ipc";
import { toolBus as bus, type WindowLayout } from "./toolBus";
import { display, project } from "./toolView";

export function WindowHost({ id, layout, current, returned, report, move, select }: {
  id: string; layout: WindowLayout; current: boolean; returned: (id: string) => void; report: (reason: string) => void;
  move: (session: string, destination: string) => void; select: (session: string) => void;
})
{
  const owner = useRef(current);
  const state = useRef(layout);
  const host = useRef<ReturnType<typeof project> | undefined>(undefined);
  const refresh = useRef<() => void>(undefined);
  const change = useEffectEvent((session: string, destination?: string) => {
    if (!layout.tabs.some(tab => tab.session === session)) { return; }
    if (destination === undefined) { select(session); }
    else if (destination === "main" || destination === "new" || layout.windows.some(w => w.id === destination)) {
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
    const root = document.getElementById("tool-" + layout.session);
    if (!root) { return; }
    host.current = project(root);
    const mutations = new MutationObserver(() => refresh.current?.());
    mutations.observe(root, { subtree: true, attributes: true, childList: true, characterData: true });
    return () => { mutations.disconnect(); host.current = undefined; };
  }, [layout.session]);
  useEffect(() => {
    let stopped = false;
    let connected = false;
    let sending = false;
    let dirty = false;
    let timer: number | undefined;
    function fail(reason: unknown) {
      if (!stopped) { report(String(reason)); returned(id); }
    }
    function publish(initial = false) {
      if (!id || stopped || !connected) { return; }
      if (sending) { dirty = true; return; }
      sending = true;
      const view = { ...state.current, ...(owner.current && host.current ? host.current.snapshot() : { title: "Instrument", paused: true, nodes: [] }) };
      void bus.send(id, { type: initial ? "InstrumentSnapshotResponse" : "InstrumentUpdatedEvent", view })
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
        case "RedockInstrumentCommand": change(state.current.session, "main"); break;
        case "MoveWindowTabCommand": change(message.session, message.destination); break;
        case "SelectWindowTabCommand": change(message.session); break;
      }
    });
    const opened = subscription.then(async () => { if (!stopped) { await dockOpen(id); } }).catch(fail);
    const timeout = window.setTimeout(() => {
      if (!connected) { fail("Tool window did not connect."); }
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

export function DetachedToolWindow({ id }: { id: string })
{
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
      if (stopped || (message.type !== "InstrumentSnapshotResponse" && message.type !== "InstrumentUpdatedEvent")) { return; }
      if (session !== message.view.session) {
        session = message.view.session;
        view.stop();
        root.current?.replaceChildren();
        view = render();
      }
      const { tabs, windows } = message.view;
      setLayout({ session, tabs, windows });
      setTitle(message.view.paused ? "Paused · Select the source circuit to resume" : message.view.title);
      view.update(message.view);
    });
    void subscription.then(() => bus.send(id, { type: "InstrumentSnapshotQuery" })).catch(reason => report(String(reason)));
    return () => { stopped = true; view.stop(); void subscription.then(stop => stop()).catch(() => {}); };
  }, [id]);
  return <main className="workbench detached-instrument">
    {layout && <header>
      <div role="tablist" aria-label="Tool tabs">{layout.tabs.map(tab =>
        <DockTab kind="tool" key={tab.session} aria-selected={layout.session === tab.session}
          onClick={() => void bus.send(id, { type: "SelectWindowTabCommand", session: tab.session }).catch(reason => report(String(reason)))}>
          {tab.label}
        </DockTab>)}</div>
      <select aria-label="Move tab to window" value="" onChange={event => void bus.send(id, {
        type: "MoveWindowTabCommand", session: layout.session, destination: event.target.value,
      }).catch(reason => report(String(reason)))}>
        <option value="" disabled>Move tab…</option><option value="new">New window</option>
        {layout.windows.filter(w => w.id !== id).map(w => <option key={w.id} value={w.id}>{w.label}</option>)}
      </select>
      <button onClick={() => void bus.send(id, { type: "MoveWindowTabCommand", session: layout.session,
        destination: "main" }).catch(reason => report(String(reason)))}>Dock back</button>
    </header>}
    <strong>{layout?.windows.find(w => w.id === id)?.label} · {title}</strong>
    {error && <p role="alert">{error}</p>}
    <div ref={root} className={"instrument-view " + (layout?.session && ["library", "properties", "templates", "groups"].includes(layout.session) ? layout.session + " tool-panel" : "")} />
  </main>;
}
