import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { serialMonitor } from "../bridge";
import { SequenceDialog } from "./SequenceDialog";
import type { Action, Channel, Config, MonitorInfo, Sequence } from "./types";
import "./serial-monitor.css";

const transcriptLimit = 256 * 1024;

function portName(port: Channel, loopback: boolean)
{
  const suffix = loopback ? " (loopback)" : "";
  return port.name + " · N" + port.net + suffix;
}

function headingPosition(left: number, top: number, pane: HTMLElement | null)
{
  const { width, height } = pane?.getBoundingClientRect() ?? { width: 560, height: 480 };
  return {
    left: Math.max(0, Math.min(window.innerWidth - width, left)),
    top: Math.max(0, Math.min(window.innerHeight - height, top)),
  };
}

interface Props { info: MonitorInfo; onProjectChange: () => Promise<void>; onClose: () => void }

export function SerialMonitor({ info, onProjectChange, onClose }: Props)
{
  const title = useId();
  const pane = useRef<HTMLElement>(null);
  const output = useRef<HTMLTextAreaElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const drag = useRef({ x: 0, y: 0 });
  const [position, setPosition] = useState(() => headingPosition(window.innerWidth - 608, 88, null));
  const [config, setConfig] = useState<Config>(() => ({
    tx: info.inputs[0]?.net ?? 0, rx: info.outputs[0]?.net ?? 0,
    baud: 115200, dataBits: 8, stopBits: 1, parity: "none",
  }));
  const [editing, setEditing] = useState(false);
  const [sequence, setSequence] = useState(info.sequence);
  const [text, setText] = useState("");
  const [cr, setCr] = useState(true);
  const [lf, setLf] = useState(false);
  const [received, setReceived] = useState("");
  const [connected, setConnected] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const polling = useRef<Promise<void> | null>(null);
  const pending = useRef(false);
  const mounted = useRef(true);
  const online = useRef(false);
  const available = !info.issue && info.outputs.length > 0;
  const listening = config.tx === 0;

  useLayoutEffect(() => {
    const fit = () => setPosition(prev => headingPosition(prev.left, prev.top, pane.current));
    const observer = new ResizeObserver(fit);
    observer.observe(pane.current!);
    window.addEventListener("resize", fit);
    pane.current?.focus();
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, []);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  useLayoutEffect(() => {
    if (output.current) { output.current.scrollTop = output.current.scrollHeight; }
  }, [received]);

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
  async function run(action: Exclude<Action, { type: "poll" | "sequence" }> | "edit")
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
      if (action.type === "send") { setText(""); }
      if (action.type !== "advance" && !listening) { input.current?.focus(); }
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

  return <section ref={pane} className="serial-monitor island" role="dialog" aria-modal="false" aria-labelledby={title}
    style={position} tabIndex={-1} onKeyDown={event => {
      event.stopPropagation();
      if (event.key === "Escape" && !busy) { event.preventDefault(); onClose(); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "s", "o"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>
    <header className="serial-row" tabIndex={0} aria-label="Move Serial monitor"
      onPointerDown={event => {
        if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
        event.preventDefault(); event.currentTarget.focus();
        drag.current = { x: event.clientX - position.left, y: event.clientY - position.top };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={event => {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) {
          setPosition(headingPosition(event.clientX - drag.current.x, event.clientY - drag.current.y, pane.current));
        }
      }}
      onKeyDown={event => {
        if (event.target !== event.currentTarget) { return; }
        const offset = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
        if (!offset) { return; }
        event.preventDefault();
        setPosition(headingPosition(position.left + offset[0], position.top + offset[1], pane.current));
      }}>
      <h2 id={title}>Serial monitor</h2>
      <span className="serial-state" data-connected={connected} role="status">{connected ? "Connected" : "Disconnected"}</span>
      <button type="button" aria-label="Close Serial monitor" disabled={busy} onClick={onClose}>×</button>
    </header>
    <div className="serial-body">
      <form className="serial-settings" onSubmit={event => {
        event.preventDefault();
        void run(connected ? { type: "disconnect" } : { type: "connect", config });
      }}>
        <fieldset disabled={busy || connected || !available} aria-label="UART configuration">
          <label>TX · Drive input<select value={config.tx} onChange={event => setConfig({ ...config, tx: Number(event.target.value) })}>
            <option value={0}>Listen only</option>
            {info.inputs.map(port => <option key={port.net} value={port.net}>{portName(port, false)}</option>)}
          </select></label>
          <label>RX · Read output<select value={config.rx} onChange={event => setConfig({ ...config, rx: Number(event.target.value) })}>
            {info.outputs.map(port => <option key={port.net} value={port.net}>{portName(port, config.tx === port.net)}</option>)}
          </select></label>
          <label>Baud<input type="number" min={1} max={100000000} required list={title + "-rates"} value={config.baud || ""}
            onChange={event => setConfig({ ...config, baud: Number(event.target.value) })} /></label>
          <datalist id={title + "-rates"}>{[1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600].map(rate =>
            <option key={rate} value={rate} />)}</datalist>
          <label>Data bits<select value={config.dataBits} onChange={event => setConfig({ ...config, dataBits: Number(event.target.value) })}>
            {[5, 6, 7, 8].map(bits => <option key={bits}>{bits}</option>)}
          </select></label>
          <label>Parity<select value={config.parity} onChange={event => setConfig({ ...config, parity: event.target.value as Config["parity"] })}>
            <option value="none">None</option><option value="even">Even</option><option value="odd">Odd</option>
          </select></label>
          <label>Stop bits<select value={config.stopBits} onChange={event => setConfig({ ...config, stopBits: Number(event.target.value) })}>
            <option>1</option><option>2</option>
          </select></label>
        </fieldset>
        <div className="serial-row">
          <button type="submit" className="serial-primary" disabled={busy || !available}>{connected ? "Disconnect" : "Connect"}</button>
          <span className="toolbar-spacer" />
          <span>Timed sequence · {info.sequenceIssue ? "Unavailable" : !listening && sequence.enabled ? "On" : "Off"}</span>
          <button type="button" disabled={busy || listening || !!info.sequenceIssue} onClick={() => void run("edit")}>Set…</button>
        </div>
      </form>
      {info.sequenceIssue && <p>{info.sequenceIssue}</p>}
      {(!available || error) && <p role="alert">{error || info.issue || "Choose a digital circuit with a readable gate output, then reopen the monitor."}</p>}
      <div className="serial-row">
        <label htmlFor={title + "-rx"}>Received data</label>
        <span className="toolbar-spacer" />
        <button type="button" title="Advance the simulation by 16 UART frames without sending data"
          disabled={busy || !connected} onClick={() => void run({ type: "advance" })}>Receive</button>
        <button type="button" onClick={() => setReceived("")}>Clear received</button>
      </div>
      <textarea id={title + "-rx"} readOnly spellCheck={false} ref={output} value={received} placeholder="Waiting for simulated RX data…" />
      <form onSubmit={event => {
        event.preventDefault();
        if (connected && !listening) { void run({ type: "send", text, cr, lf }); }
      }}>
        <div className="serial-row">
          <label htmlFor={title + "-tx"}>Send now</label><span className="toolbar-spacer" />
          <label><input type="checkbox" disabled={listening} checked={cr} onChange={event => setCr(event.target.checked)} />Add CR</label>
          <label><input type="checkbox" disabled={listening} checked={lf} onChange={event => setLf(event.target.checked)} />Add LF</label>
        </div>
        <div className="serial-row">
          <input id={title + "-tx"} ref={input} disabled={listening} readOnly={busy} type="text" spellCheck={false} value={text}
            onChange={event => setText(event.target.value)} onKeyDown={event => {
              if (event.key === "Enter" && (event.repeat || event.nativeEvent.isComposing)) { event.preventDefault(); }
            }} />
          <button className="serial-primary" type="submit" disabled={busy || !connected || listening}>Send</button>
        </div>
      </form>
      <small>Simulated UART · Windows-1252 · Up to 4,096 bytes per connection, including line endings and timed data.</small>
    </div>
    {editing && <SequenceDialog session={info.session} initial={sequence} onApply={apply} onClose={() => setEditing(false)} />}
  </section>;
}
