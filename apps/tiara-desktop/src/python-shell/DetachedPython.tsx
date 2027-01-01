import { mainWindow, WindowMenu } from "../docking/WindowMenu";
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PythonView } from "./PythonView";
import { pythonDockId } from "./dockId";
import type { ShellAction, ShellView } from "./types";

const channelName = "tiara:python-dock:";

type Request =
  | { kind: "connect"; client: string }
  | { kind: "flush"; client: string }
  | { kind: "action"; client: string; sequence: number; generation: number; action: ShellAction };
type Reply =
  | { kind: "initial"; client: string; state: ShellView }
  | { kind: "ready"; client: string }
  | { kind: "change"; client: string; sequence: number; changes: Partial<ShellView> };

// Only send changed fields. A terminal transcript and plot can be several MiB,
// and neither needs to cross windows for each keypress in the script.
function changesSince(previous: ShellView, state: ShellView): Partial<ShellView>
{
  const keys = Object.keys(state) as (keyof ShellView)[];
  return Object.fromEntries(keys.filter(key => previous[key] !== state[key]).map(key => [key, state[key]]));
}

export function usePythonDock(detached: boolean, state: ShellView, dispatch: (action: ShellAction) => void)
{
  const peer = useRef<{ channel: BroadcastChannel; client: string; sequence: number; previous: ShellView } | null>(null);
  const receive = useEffectEvent((channel: BroadcastChannel, message: Request) => {
    if (!detached) { return; }
    const { client } = message;
    if (message.kind === "connect") {
      peer.current = { channel, client, sequence: 0, previous: state };
      channel.postMessage({ kind: "initial", client, state } satisfies Reply);
      return;
    }
    const target = peer.current;
    if (message.kind === "flush" && client === target?.client) {
      channel.postMessage({ kind: "ready", client } satisfies Reply);
      return;
    }
    if (message.kind !== "action" || !target || client !== target.client || message.sequence <= target.sequence) { return; }
    target.sequence = message.sequence;
    const { action } = message;
    if (message.generation !== state.generation || (state.pending && (action.type === "input" || action.type === "source"))) {
      channel.postMessage({ kind: "change", client, sequence: target.sequence,
        changes: { source: state.source, input: state.input } } satisfies Reply);
      return;
    }
    // A Run or Save message may already be queued behind the last keystroke.
    // Commit the keystroke before handling that message.
    flushSync(() => dispatch(action));
  });

  useEffect(() => {
    if (!detached || typeof BroadcastChannel === "undefined") { return; }
    const channel = new BroadcastChannel(channelName + pythonDockId);
    channel.onmessage = (event: MessageEvent<Request>) => receive(channel, event.data);
    return () => { peer.current = null; channel.close(); };
  }, [detached]);

  useLayoutEffect(() => {
    const target = peer.current;
    if (!detached || !target) { return; }
    const changes = changesSince(target.previous, state);
    target.previous = state;
    if (Object.keys(changes).length) {
      target.channel.postMessage({ kind: "change", client: target.client, sequence: target.sequence, changes } satisfies Reply);
    }
  }, [detached, state]);
}

export function DetachedPython({ onRedock, token }: { token?: string; onRedock: () => void })
{
  const [state, setState] = useState<ShellView>();
  const [menu, setMenu] = useState<HTMLSpanElement | null>(null);
  const [waiting, setWaiting] = useState(false);
  const connection = useRef<BroadcastChannel | null>(null);
  const [client] = useState(() => crypto.getRandomValues(new Uint32Array(4)).join("-"));
  const sequence = useRef(0);
  const typing = useRef({ source: 0, input: 0 });
  const [returning, setReturning] = useState(false);
  const dock = useEffectEvent(onRedock);

  useEffect(() => {
    const host = token ?? new URLSearchParams(location.search).get("pythonDockId");
    if (typeof BroadcastChannel === "undefined" || !host) { setWaiting(true); return; }
    const channel = new BroadcastChannel(channelName + host);
    connection.current = channel;
    let connected = false;
    const request = () => channel.postMessage({ kind: "connect", client } satisfies Request);
    const retry = window.setInterval(request, 300);
    const timeout = window.setTimeout(() => setWaiting(true), 5000);
    channel.onmessage = ({ data }: MessageEvent<Reply>) => {
      if (client !== data.client) { return; }
      if (data.kind === "initial" && !connected) {
        connected = true;
        window.clearInterval(retry);
        window.clearTimeout(timeout);
        setState(data.state);
      } else if (data.kind === "ready" && connected) {
        setReturning(false);
        dock();
      } else if (data.kind === "change" && connected) {
        const changes = { ...data.changes };
        // Older echoes must never replace newer text or move the caret.
        if (data.sequence < typing.current.source) { delete changes.source; }
        if (data.sequence < typing.current.input) { delete changes.input; }
        setState(view => view && { ...view, ...changes });
      }
    };
    request();
    return () => {
      window.clearInterval(retry);
      window.clearTimeout(timeout);
      connection.current = null;
      channel.close();
    };
  }, [client, token]);

  // Let the owner apply the last edit before destroying this webview.
  function requestDock()
  {
    if (returning) { return; }
    if (!connection.current || !state || waiting) { onRedock(); return; }
    setReturning(true);
    connection.current.postMessage({ kind: "flush", client } satisfies Request);
  }
  const nativeClose = useEffectEvent(requestDock);
  useEffect(() => {
    if (token) {
      window.addEventListener("tiara:flush-editor", nativeClose);
      return () => window.removeEventListener("tiara:flush-editor", nativeClose);
    }
    const subscription = getCurrentWindow().onCloseRequested(event => {
      event.preventDefault();
      nativeClose();
    });
    void subscription.catch(() => setWaiting(true));
    return () => { void subscription.then(remove => remove()).catch(() => {}); };
  }, []);
  useEffect(() => {
    if (!returning) { return; }
    const timeout = window.setTimeout(() => { setWaiting(true); setReturning(false); }, 5000);
    return () => window.clearTimeout(timeout);
  }, [returning]);

  function send(action: ShellAction)
  {
    if (!state || !connection.current) { return; }
    const next = ++sequence.current;
    if (action.type === "source" || action.type === "input") {
      typing.current[action.type] = next;
      setState(view => view && { ...view, [action.type]: action.value });
    }
    connection.current.postMessage({ kind: "action", client, sequence: next, generation: state.generation, action } satisfies Request);
  }

  return <main className="py-detached island">
    <div className="py-controls py-files">
      <span className="py-slot" ref={setMenu} />
      <span className="toolbar-spacer" />
      {!token && <WindowMenu disabled={returning} targets={mainWindow} move={requestDock} />}
    </div>
    {state ? <PythonView active focused={!returning} floating menu={menu} state={state} send={send} onClose={requestDock} />
      : <p role="status">{waiting ? "Python Shell is unavailable. Dock in the main window to continue." : "Connecting to Python Shell…"}</p>}
  </main>;
}
