import { useEffect, useLayoutEffect, useState } from "react";
import { onPcbExit, type exportGerberLayer, type pcbDesign } from "../bridge";
import type { GerberPreview } from "../gerber/types";
import type { Action, PcbView } from "../pcb-design/types";
import type { EditorPanel } from "./DockSpace";
import { dockDone } from "./ipc";

export type WindowPanel =
  | { id: "pcb"; view: PcbView; execute: typeof pcbDesign }
  | { id: "gerber"; view: GerberPreview; exportLayer: typeof exportGerberLayer; open: (index: number) => void };

export type PanelRequest =
  | { kind: "board"; action: Action }
  | { kind: "export"; index: number };

export function panelChannel(id: string, token: string) {
  return new BroadcastChannel("tiara:panel:" + id + ":" + token);
}

class Host {
  state = { values: new Map<string, unknown>() };
  channel?: BroadcastChannel;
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
    if (request.kind === "export" && panel.id === "gerber" && panel.view.layers[request.index]) {
      return panel.exportLayer(panel.view.session, request.index);
    }
    throw new Error("The detached panel request is out of date.");
  }

  start() {
    // Clone before unmount. Cleanup of the old view only touches its own map.
    this.state = { values: new Map(this.state.values) };
    const panelDockId = Array.from(crypto.getRandomValues(new Uint8Array(16)),
      byte => byte.toString(16).padStart(2, "0")).join("");
    const channel = panelChannel(this.panel.id, panelDockId);
    this.channel = channel;
    channel.onmessage = ({ data }) => {
      if (this.channel !== channel) { return; }
      if (data.kind === "hello") {
        this.connected = true;
        channel.postMessage({ kind: "initial", view: this.panel.view, values: this.state.values });
      } else if (data.kind === "state" && data.values instanceof Map) {
        this.state.values = data.values;
        if (data.done) { channel.postMessage({ kind: "received" }); }
      } else if (data.kind === "edit" && this.panel.id === "gerber") {
        this.panel.open(data.index);
      } else if (data.kind === "request") {
        const reply = (result: unknown) => {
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
    this.connected = false;
  }
}

export function usePanelWindows(panels: EditorPanel[], floating: string[], report: (reason: string) => void) {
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
      void dockDone("pcb").catch(reason => { setExit(false); report(String(reason)); });
    }).catch(reason => report(String(reason)));
    function warn(e: BeforeUnloadEvent) { if (dirty) { e.preventDefault(); e.returnValue = ""; } }
    window.addEventListener("beforeunload", warn);
    return () => { window.removeEventListener("beforeunload", warn); void stop.then(unsubscribe => unsubscribe?.()); };
  }, [away, dirty, report]);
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
