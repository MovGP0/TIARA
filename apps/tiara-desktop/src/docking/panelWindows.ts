import { useEffect, useLayoutEffect, useState } from "react";
import { onPcbExit, type exportGerberLayer, type pcbDesign } from "../bridge";
import type { GerberLayer, GerberPreview } from "../gerber/types";
import type { Action, PcbView } from "../pcb-design/types";
import type { ViewState } from "./panelState";
import type { EditorPanel } from "./DockSpace";

export type WindowPanel =
  | { id: "pcb"; view: PcbView; execute: typeof pcbDesign }
  | { id: "gerber"; view: GerberPreview; exportLayer: typeof exportGerberLayer; open: (index: number) => void };

export type PanelRequest =
  | { kind: "board"; action: Action }
  | { kind: "export"; index: number };

type PanelSnapshotQuery = { kind: "hello" };
type PanelStateEvent = { kind: "state"; values: ViewState; done?: boolean };
type EditLayerCommand = { kind: "edit"; index: number };
type PanelActionCommand = { kind: "request"; key: number; request: PanelRequest };
type ReturnPanelCommand = { kind: "ReturnPanelCommand" };
type PanelSnapshotResponse = { kind: "initial"; view: WindowPanel["view"]; values: ViewState };
type PanelReceivedEvent = { kind: "received" };
export type PanelResult = { value: unknown } | { error: string };
type PanelActionResponse = { kind: "reply"; key: number; result: PanelResult };
type LayerUpdatedEvent = { kind: "layer"; index: number; layer: GerberLayer };

type ToHost = PanelSnapshotQuery | PanelStateEvent | EditLayerCommand | PanelActionCommand;
type ToPanel = ReturnPanelCommand | PanelSnapshotResponse | PanelReceivedEvent | PanelActionResponse | LayerUpdatedEvent;

// Keep the native channel's untyped postMessage overload private.
interface PanelChannel<Incoming, Outgoing> {
  onmessage: ((event: MessageEvent<Incoming>) => void) | null;
  postMessage(message: Outgoing): void;
  close(): void;
}
type HostChannel = PanelChannel<ToHost, ToPanel>;
export type DetachedChannel = PanelChannel<ToPanel, ToHost>;

export function panelChannel(id: string, token: string, role: "host"): HostChannel;
export function panelChannel(id: string, token: string, role: "panel"): DetachedChannel;
export function panelChannel(id: string, token: string, _role: "host" | "panel") {
  return new BroadcastChannel("tiara:panel:" + id + ":" + token);
}

class Host {
  state = { values: new Map<string, unknown>() };
  channel?: HostChannel;
  token?: string;
  connected = false;
  constructor(public panel: WindowPanel) {}

  update(next: WindowPanel) {
    if (this.connected && next.id === "gerber" && this.panel.id === "gerber") {
      const old = this.panel.view.layers;
      next.view.layers.forEach((layer, index) => {
        if (layer !== old[index]) { this.channel?.postMessage({ kind: "layer", index, layer }); }
      });
    }
    this.panel = next;
  }

  async execute(request: PanelRequest) {
    const panel = this.panel;
    if (request.kind === "board" && panel.id === "pcb") {
      const { action } = request;
      if (action.kind !== "open" && action.kind !== "close" && action.session === panel.view.session &&
          action.revision === panel.view.revision) {
        return panel.execute(action);
      }
    }
    if (request.kind === "export" && Number.isSafeInteger(request.index) && panel.id === "gerber" && panel.view.layers[request.index]) {
      return panel.exportLayer(panel.view.session, request.index);
    }
    throw new Error("The detached panel request is out of date.");
  }

  start() {
    // Clone before unmount. Cleanup of the old view only touches its own map.
    this.state = { values: new Map(this.state.values) };
    const panelDockId = Array.from(crypto.getRandomValues(new Uint8Array(16)),
      byte => byte.toString(16).padStart(2, "0")).join("");
    const channel = panelChannel(this.panel.id, panelDockId, "host");
    this.channel = channel;
    this.token = panelDockId;
    channel.onmessage = ({ data }) => {
      if (!data || this.channel !== channel) { return; }
      if (data.kind === "hello") {
        this.connected = true;
        channel.postMessage({ kind: "initial", view: this.panel.view, values: this.state.values });
      } else if (data.kind === "state" && data.values instanceof Map) {
        this.state.values = data.values;
        if (data.done) { channel.postMessage({ kind: "received" }); }
      } else if (data.kind === "edit" && this.panel.id === "gerber" && Number.isSafeInteger(data.index) && this.panel.view.layers[data.index]) {
        this.panel.open(data.index);
      } else if (data.kind === "request" && Number.isSafeInteger(data.key)) {
        const reply = (result: PanelResult) => {
          if (this.channel === channel) { channel.postMessage({ kind: "reply", key: data.key, result }); }
        };
        void this.execute(data.request).then(value => reply({ value }), error => reply({ error: String(error) }));
      }
    };
    return { panelDockId, panelSession: this.panel.view.session };
  }

  stop() {
    this.channel?.close();
    this.channel = undefined;
    this.token = undefined;
    this.connected = false;
  }
}

export function usePanelWindows(panels: EditorPanel[], floating: string[], returnBoard: () => void, report: (reason: string) => void) {
  const [hosts] = useState(() => new Map<string, Host>());
  const [exit, setExit] = useState(false);
  useLayoutEffect(() => {
    for (const [id, host] of hosts) {
      const next = panels.find(p => p.id === id)?.window;
      if (next?.view.session !== host.panel.view.session) { host.stop(); hosts.delete(id); }
      else { host.update(next); }
    }
  });
  useEffect(() => () => { hosts.forEach(host => host.stop()); }, [hosts]);

  const away = floating.includes("pcb");
  const dirty = panels.some(p => p.id === "pcb" && p.modified);
  useEffect(() => {
    if (!away) { return; }
    const stop = onPcbExit(() => {
      setExit(true);
      returnBoard();
    }).catch(reason => report(String(reason)));
    function warn(e: BeforeUnloadEvent) { if (dirty) { e.preventDefault(); e.returnValue = ""; } }
    window.addEventListener("beforeunload", warn);
    return () => { window.removeEventListener("beforeunload", warn); void stop.then(unsubscribe => unsubscribe?.()); };
  }, [away, dirty, report, returnBoard]);
  useEffect(() => {
    if (exit && !away) { setExit(false); panels.find(p => p.id === "pcb")?.onClose(); }
  }, [exit, away, panels]);
  return {
    host: (id: string) => hosts.get(id),
    state: (panel?: WindowPanel) => {
      if (!panel) { return null; }
      const old = hosts.get(panel.id);
      if (old?.panel.view.session === panel.view.session) { return old.state; }
      const host = new Host(panel);
      hosts.set(panel.id, host);
      return host.state;
    },
  };
}
