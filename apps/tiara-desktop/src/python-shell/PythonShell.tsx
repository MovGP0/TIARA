import { useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from "react";
import { openWebsite, pythonShell } from "../bridge";
import { createPortal } from "react-dom";
import { MenuBar } from "../MenuBar";
import { EditorSettings, editorFont } from "./EditorSettings";
import { TerminalSplit } from "./TerminalSplit";
import { Dialog } from "../shared/Dialog";
import { trapFocus, useModal } from "../shared/modal";
import { ScriptEditor } from "./ScriptEditor";
import type { FileAction, PythonMode, PythonSession, RunReport, ScriptFont } from "./types";
import "./python-shell.css";

const prompt = ">>>  ";
const example = [
  "# Voltage divider",
  "supply = 5.0",
  "r1 = 1000",
  "r2 = 1000",
  "",
  "current = supply / (r1 + r2)",
  "voltage = current * r2",
  "",
  'print(f"Output voltage   {voltage:.2f} V")',
  'print(f"Series current   {current * 1000:.2f} mA")',
  "",
].join("\n");

interface Props {
  info: PythonSession;
  tab: HTMLElement;
  menu: HTMLElement | null;
  active: boolean;
  onActivate: () => void;
  editable: boolean;
  onPlace: (text: string, font: ScriptFont) => Promise<void>;
  onClose: () => void;
}

function resultText(report: RunReport)
{
  let text = report.output.replace(/\r\n?/g, "\n");
  if (text && !text.endsWith("\n")) { text += "\n"; }
  if (report.timedOut) { text += "Timeout received\n"; }
  else if (report.cancelled) { text += "Cancelled\n"; }
  else if (report.exitCode !== 0) { text += report.exitCode === null ? "Process terminated\n" : "Exit code " + report.exitCode + "\n"; }
  return text;
}

function resultImage(bytes: number[])
{
  let binary = "";
  for (let i = 0; i < bytes.length; i += 16384) { binary += String.fromCharCode(...bytes.slice(i, i + 16384)); }
  return "data:image/png;base64," + btoa(binary);
}

function ResultViewer({ image, onClose }: { image: string; onClose: () => void })
{
  const viewer = useModal("button");
  return <dialog ref={viewer} className="workbench-dialog py-image" aria-label="PyImage.png"
    onCancel={event => { event.preventDefault(); event.stopPropagation(); onClose(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, viewer.current!); }}>
    <header><h2>PyImage.png</h2><button type="button" aria-label="Close image" onClick={onClose}>×</button></header>
    <img src={image} alt="Python result" />
  </dialog>;
}

export function PythonShell({ info, active, tab, menu, onActivate, editable, onPlace, onClose }: Props)
{
  const { session } = info;
  const pane = useRef<HTMLElement>(null);
  const [settings, setSettings] = useState(false);
  const [expanded, setExpanded] = useState(true);
  const terminal = useRef<HTMLTextAreaElement>(null);
  const [mode, setMode] = useState<PythonMode>("normal");
  const [file, setFile] = useState({ path: "noname.py", text: info.script?.text ?? "" });
  const [source, setSource] = useState(file.text);
  const [generation, setGeneration] = useState(0);
  const [font, setFont] = useState<ScriptFont>(() => info.script?.font ?? editorFont());
  const [history, setHistory] = useState(prompt);
  const [input, setInput] = useState("");
  const [image, setImage] = useState("");
  const [enlarged, setEnlarged] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState<"file" | "running" | "stopping" | "placing" | null>(null);
  const [confirm, setConfirm] = useState<(() => void) | null>(null);
  const python = mode === "normal";
  const running = pending === "running" || pending === "stopping";
  const dirty = file.text !== source;
  const busy = !!pending;
  const bytes = useMemo(() => new TextEncoder().encode(source).length, [source]);
  const oversized = bytes > 1024 * 1024;

  function replace(action: () => void)
  {
    if (busy) { setError(running ? "Stop the program before closing." : "Wait for the current operation to finish."); return; }
    if (dirty) { setConfirm(() => action); }
    else { action(); }
  }

  function requestClose()
  {
    if (busy || dirty) { onActivate(); }
    replace(onClose);
  }
  const closeBeforeExit = useEffectEvent(requestClose);
  useLayoutEffect(() => {
    if (!active) { return; }
    tab.querySelector("button")?.scrollIntoView({ block: "nearest", inline: "nearest" });
    pane.current?.querySelector<HTMLTextAreaElement>(".py-code textarea")?.focus();
  }, [active, generation, tab]);
  useEffect(() => {
    const listener = pythonShell.beforeExit(() => closeBeforeExit());
    listener.catch(reason => setError(String(reason)));
    return () => { void listener.then(stop => stop(), () => {}); };
  }, []);
  useLayoutEffect(() => {
    const field = terminal.current!;
    field.setSelectionRange(field.value.length, field.value.length);
    field.scrollTop = field.scrollHeight;
  }, [history, running, expanded, active]);

  function clear()
  {
    setHistory(prompt); setInput(""); setImage("");
    terminal.current?.focus();
  }

  async function fileAction(action: FileAction, target = mode, initial = "")
  {
    if (busy || (oversized && (action === "save" || action === "saveAs"))) { return; }
    setPending("file"); setError("");
    try
    {
      const text = action === "terminal" ? history + input : action === "save" || action === "saveAs" ? source : "";
      const result = await pythonShell.file(session, target, action, text);
      if (!result || action === "terminal") { return; }
      setFile(result);
      if (action === "open" || action === "new") {
        setMode(target); setSource(initial || result.text); setGeneration(value => value + 1);
        setHistory(prompt); setInput(""); setImage("");
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { setPending(null); }
  }

  async function execute(command: boolean)
  {
    const text = command ? input : source;
    if (busy || !text.trim()) { return; }
    if (new TextEncoder().encode(text).length > 1024 * 1024) { setError("The input exceeds 1 MiB."); return; }
    const before = command ? history + input + "\n" : "";
    setExpanded(true); setPending("running"); setError(""); setHistory(before); setInput(""); setImage("");
    try
    {
      const report = await pythonShell.run(session, mode, text, command);
      const output = before + resultText(report);
      const recent = output.length > 2 * 1024 * 1024 ? "[Earlier commands removed]\n" + output.slice(-2 * 1024 * 1024) : output;
      setHistory(recent + prompt);
      if (report.image) { setImage(resultImage(report.image)); }
    }
    catch (reason) { setError(String(reason)); setHistory(before + prompt); }
    finally { setPending(null); }
  }

  async function stop()
  {
    setPending("stopping");
    try { await pythonShell.stop(session); }
    catch (reason) { setPending(state => state === "stopping" ? "running" : state); setError(String(reason)); }
  }

  async function place()
  {
    if (bytes > 65536) { setError("A schematic script can contain up to 65,536 UTF-8 bytes."); return; }
    setError(""); setPending("placing");
    try { await onPlace(source, font); onClose(); }
    catch (reason) { setError(String(reason)); setPending(null); }
  }

  function help() { void openWebsite("pythonShell").catch(reason => setError(String(reason))); }
  function selectAll() { terminal.current?.focus(); terminal.current?.select(); }
  function copy()
  {
    selectAll();
    if (!navigator.clipboard) { setError("Clipboard unavailable. Press Ctrl+C to copy the selection."); return; }
    void navigator.clipboard.writeText(history + input).catch(reason => setError(String(reason)));
  }

  const shortcut = useEffectEvent((event: KeyboardEvent) => {
    if (!active || event.defaultPrevented || event.isComposing || event.altKey || document.querySelector("dialog[open]")) { return; }
    if (event.key === "F1") { event.preventDefault(); if (!event.repeat) { help(); } return; }
    if (event.key === "F5") {
      event.preventDefault();
      if (!event.repeat) { void execute(false); }
    }
    if (event.ctrlKey || event.metaKey) {
      const key = event.key.toLowerCase();
      if (!["n", "s", "o", "w", ","].includes(key)) { return; }
      event.preventDefault();
      if (busy || event.repeat) { return; }
      if (key === "w") { requestClose(); return; }
      if (key === ",") { setSettings(true); return; }
      if (key === "s") { void fileAction(event.shiftKey ? "saveAs" : "save"); }
      else { replace(() => void fileAction(key === "n" ? "new" : "open")); }
    }
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => shortcut(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  const filename = file.path.split(/[\\/]/).pop();
  return <>
    {createPortal(<>
      <button role="tab" className={"editor-tab py-tab" + (active ? " active" : "")} aria-selected={active}
        aria-controls="python-editor" title={file.path} onClick={onActivate}>
        <b aria-hidden="true">&lt;/&gt;</b><span>{filename}</span>
        {dirty && <span className="dirty-dot" aria-label="Unsaved changes" />}
      </button>
      <button type="button" className="py-close" aria-label="Close Python Shell" title="Close Python Shell (Ctrl+W)" onClick={requestClose}>×</button>
    </>, tab)}
    {active && menu && createPortal(<MenuBar menus={[
      { label: "File", items: [
        { label: "New script", shortcut: "Ctrl+N", disabled: busy, run: () => replace(() => void fileAction("new")) },
        { label: "Open…", shortcut: "Ctrl+O", disabled: busy, run: () => replace(() => void fileAction("open")) },
        { label: "Save", shortcut: "Ctrl+S", disabled: busy || oversized, run: () => void fileAction("save") },
        { label: "Save as…", shortcut: "Ctrl+Shift+S", disabled: busy || oversized, run: () => void fileAction("saveAs") },
        { label: "Close tab", shortcut: "Ctrl+W", run: requestClose },
      ] },
      { label: "View", items: [
        { label: "Terminal", checked: expanded, run: () => setExpanded(!expanded) },
        { label: "Editor settings…", shortcut: "Ctrl+,", run: () => setSettings(true) },
      ] },
      { label: "Run", items: [
        { label: "Run script", shortcut: "F5", disabled: busy || oversized || !source.trim(), run: () => void execute(false) },
        { label: "Stop", disabled: pending !== "running", run: () => void stop() },
      ] },
      { label: "Help", items: [{ label: "Python Shell", shortcut: "F1", run: help }] },
    ]} />, menu)}
    <section ref={pane} className="python-shell" role="tabpanel" aria-label="Python Shell" id="python-editor" hidden={!active}>
      <div className="py-controls py-files">
        {running ? <button className="primary" type="button" disabled={pending === "stopping"} onClick={() => void stop()}>Stop</button> :
          <button className="primary" type="button" disabled={busy || oversized || !source.trim()}
            onClick={() => void execute(false)}><span aria-hidden="true">▶ </span>Run <kbd>F5</kbd></button>}
        <select disabled={busy} aria-label="Mode" value={mode} onChange={event => {
          const next = event.target.value as PythonMode;
          replace(() => void fileAction("new", next));
        }}>
          <option value="normal">Python</option>
          <option value="nodalSolver">Nodal solver</option>
          <option value="nodalResistance">Nodal resistance</option>
        </select>
        <button type="button" disabled={busy || oversized} title="Ctrl+S" onClick={() => void fileAction("save")}>Save</button>
        {python && <button type="button" disabled={busy || !editable || !source.trim() || oversized}
          onClick={() => void place()}>{info.script ? "Update schematic" : "Place on schematic"}</button>}
        <span className="toolbar-spacer" />
        {python && <button disabled={busy} className="py-example" type="button" onClick={() => replace(() => void fileAction("new", mode, example))}>
          Voltage divider example
        </button>}
        <button type="button" title="Editor settings (Ctrl+,)" onClick={() => setSettings(true)}>Settings</button>
      </div>
      <div className="py-split">
        <ScriptEditor key={generation} language={python ? "python" : undefined} font={font} filename={file.path} dirty={dirty} value={source} onChange={setSource} busy={busy} />
        <TerminalSplit expanded={expanded}>
          <div className="py-controls py-output">
            <h3>Terminal</h3>
            <span role="status">{running ? pending === "stopping" ? "Stopping…" : "Running · 60 s limit" : "Each command runs in a new process."}</span>
            {expanded && <><button type="button" disabled={busy} onClick={clear}>Clear</button>
            <button type="button" onClick={selectAll}>Select all</button>
            <button type="button" onClick={copy}>Copy all</button>
            <button type="button" disabled={busy} onClick={() => void fileAction("terminal")}>Save output…</button></>}
            <button type="button" onClick={() => setExpanded(!expanded)} aria-expanded={expanded}
              aria-label={expanded ? "Collapse terminal" : "Expand terminal"}>{expanded ? "⌄" : "⌃"}</button>
          </div>
          <div className="py-terminal" hidden={!expanded}>
            <textarea ref={terminal} aria-label="Terminal" spellCheck={false} readOnly={busy}
              style={{ fontFamily: font.family + ", monospace", fontSize: font.size }}
              value={history + input} onChange={event => {
                if (event.target.value.startsWith(history)) { setInput(event.target.value.slice(history.length)); }
              }}
              onKeyDown={event => {
                if (busy || event.nativeEvent.isComposing) { return; }
                const field = event.currentTarget;
                if (field.selectionStart === history.length && field.selectionEnd === history.length &&
                  (event.key === "Backspace" || event.key === "ArrowLeft") && !event.shiftKey) { event.preventDefault(); }
                if (event.key === "Enter" && !event.shiftKey) {
                  event.preventDefault();
                  if (event.currentTarget.selectionStart >= history.length && !event.repeat) { void execute(true); }
                }
              }} />
            {image && <button className="py-thumbnail" type="button" onClick={() => setEnlarged(true)}
              title="Enlarge PyImage.png"><img src={image} alt="Python result" /></button>}
          </div>
        </TerminalSplit>
      </div>
      <div className="py-notice"><span className="py-version" title={info.path}>{info.version}</span><span>{python ? "Run only trusted code. Scripts have access to your files." :
        "CSV input requires the configured " + (mode === "nodalSolver" ? "nodal solver." : "nodal resistance tool.")}</span>{!editable && <span>Activate the original editable sheet to place this script.</span>}</div>
      {(oversized || error) && <p className="dialog-error" role="alert">{oversized ? "The source exceeds 1 MiB." : error}</p>}
      {settings && <EditorSettings font={font} onApply={setFont} onClose={() => setSettings(false)} />}
      {confirm && <Dialog title="Discard unsaved changes?" busy={false} showHelp={false} helpAvailable={false}
        initialFocus="footer button:not(.primary)" submitLabel="Discard changes" onCancel={() => setConfirm(null)}
        onSubmit={() => { setConfirm(null); confirm(); }} error="">
        <p>Changes to {file.path} will be lost. Cancel to save them first.</p>
      </Dialog>}
      {enlarged && <ResultViewer image={image} onClose={() => setEnlarged(false)} />}
    </section>
  </>;
}
