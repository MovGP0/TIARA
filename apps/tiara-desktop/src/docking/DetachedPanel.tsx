import { mainWindow, WindowMenu } from "./WindowMenu";
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { GerberViewer } from "../gerber/GerberViewer";
import type { GerberPreview } from "../gerber/types";
import { PcbDesign } from "../pcb-design/PcbDesign";
import type { PcbView } from "../pcb-design/types";
import { dockDone } from "./ipc";
import { PanelState, type ViewState } from "./panelState";
import { panelChannel, type DetachedChannel, type PanelRequest, type PanelResult } from "./panelWindows";

const nativeToken = new URLSearchParams(location.search).get("panelDockId") ?? "";

export function DetachedPanel({ id, token = nativeToken, onReturn }: { token?: string; onReturn?: () => void; id: "pcb" | "gerber" }) {
  const [view, setView] = useState<PcbView | GerberPreview>();
  const [error, setError] = useState("");
  const [returning, setReturning] = useState(false);
  const channel = useRef<DetachedChannel>(null);
  const busy = useRef(false);
  const closing = useRef(false);
  const sequence = useRef(0);
  const [pending] = useState(() => new Map<number, (reply: PanelResult) => void>());
  const [state] = useState(() => {
    const values: ViewState = new Map();
    let scheduled = false;
    return { values, changed() {
      if (scheduled) { return; }
      scheduled = true;
      queueMicrotask(() => {
        scheduled = false;
        if (!closing.current) { channel.current?.postMessage({ kind: "state", values }); }
      });
    } };
  });

  function redock() {
    if (busy.current || closing.current || pending.size || document.querySelector("dialog[open]")) { return; }
    closing.current = true;
    setReturning(true);
    channel.current?.postMessage({ kind: "state", values: state.values, done: true });
  }
  useEffect(() => {
    if (!/^[a-f0-9]{32}$/.test(token)) { setError("Missing window identity."); return; }
    const bus = panelChannel(id, token, "panel");
    channel.current = bus;
    function failed(reason: unknown) {
      closing.current = false;
      setReturning(false);
      setError(String(reason));
    }
    const subscribed = listen<string>("tiara:dock-close", ({ payload }) => {
      if (payload === id) { redock(); }
    });
    let started = false;
    const timeout = setTimeout(() => { if (!started) { failed("The workbench did not respond. Close this window and retry."); } }, 10000);
    bus.onmessage = ({ data }) => {
      if (!data) { return; }
      if (data.kind === "ReturnPanelCommand") { redock(); }
      if (data.kind === "initial" && !started && data.values instanceof Map &&
          typeof data.view?.session === "string" && (id === "gerber"
            ? "layers" in data.view && Array.isArray(data.view.layers)
            : "revision" in data.view && Number.isSafeInteger(data.view.revision))) {
        started = true;
        for (const [k, value] of data.values) { state.values.set(k, value); }
        setView(data.view);
        if (!onReturn) { void dockDone(id, token, true).catch(failed); }
      } else if (data.kind === "received" && closing.current) {
        if (onReturn) { onReturn(); } else { void dockDone(id, token).catch(failed); }
      } else if (data.kind === "reply" && data.result && typeof data.result === "object" &&
          ("value" in data.result || ("error" in data.result && typeof data.result.error === "string"))) {
        pending.get(data.key)?.(data.result);
        pending.delete(data.key);
      } else if (data.kind === "layer" && id === "gerber" && Number.isSafeInteger(data.index) && data.layer?.geometry) {
        setView(old => old && "layers" in old ? { ...old,
          layers: old.layers.map((item, index) => data.index === index ? data.layer : item) } : old);
      }
    };
    void subscribed.then(() => bus.postMessage({ kind: "hello" })).catch(failed);
    function close(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "w") { e.preventDefault(); redock(); }
    }
    window.addEventListener("keydown", close, true);
    window.addEventListener("tiara:flush-editor", redock);
    return () => {
      window.removeEventListener("keydown", close, true);
      window.removeEventListener("tiara:flush-editor", redock);
      clearTimeout(timeout);
      void subscribed.then(stop => stop()).catch(() => {});
      channel.current = null;
      bus.close();
    };
  }, [id, pending, state, token]);

  function request<T>(request: PanelRequest) {
    return new Promise<T>((resolve, reject) => {
      if (closing.current || !channel.current) { reject(new Error("Panel is returning to the workbench.")); return; }
      const key = ++sequence.current;
      pending.set(key, reply => "error" in reply ? reject(new Error(reply.error)) : resolve(reply.value as T));
      channel.current.postMessage({ kind: "request", key, request });
    });
  }
  function onBusy(value: boolean) { busy.current = value; }
  return <PanelState.Provider value={state}>
    <header className="title-bar">
      <strong>{id === "pcb" ? "PCB Design" : "Gerber Viewer"}</strong>
      {view && "dirty" in view && view.dirty && <span aria-label="Unsaved changes" className="dirty-dot" />}
      <span className="toolbar-spacer" />
      {!onReturn && <WindowMenu disabled={!view || returning} targets={mainWindow} move={redock} />}
    </header>
    {error && <div role="alert" className="dialog-error">{error}</div>}
    {view && ("layers" in view ?
      <GerberViewer {...view} active visible closeRequest={0} onClose={redock} onBusy={onBusy}
        onEditSource={index => channel.current?.postMessage({ kind: "edit", index })}
        exportLayer={(_, index) => request<string | null>({ kind: "export", index })} /> :
      <PcbDesign initial={view} active visible detached closeRequest={0} onClose={redock} onBusy={onBusy}
        onModified={() => {}} onActivate={() => {}} onView={setView}
        execute={action => request<PcbView | null>({ kind: "board", action })} />)}
  </PanelState.Provider>;
}
