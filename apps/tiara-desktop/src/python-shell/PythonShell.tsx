import { useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from "react";
import { openWebsite, pythonShell } from "../bridge";
import { createPortal } from "react-dom";
import { editorFont } from "./EditorSettings";
import { PythonView } from "./PythonView";
import { usePythonDock } from "./DetachedPython";
import type { ShellView, ShellAction, FileAction, PythonMode, PythonSession, RunReport, ScriptFont } from "./types";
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
  tab?: HTMLElement | null;
  detached?: boolean;
  focused?: boolean;
  onRedock?: () => void;
  onTabState?: (state: { name: string; dirty: boolean }) => void;
  closeRequest?: number;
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

export function PythonShell({ info, active, tab, menu, onActivate, editable, onPlace, onClose,
  detached = false, focused = active, onRedock, onTabState, closeRequest }: Props)
{
  const { session } = info;
  const [height, setHeight] = useState(30);
  const [expanded, setExpanded] = useState(true);
  const [mode, setMode] = useState<PythonMode>("normal");
  const [file, setFile] = useState({ path: "noname.py", text: info.script?.text ?? "" });
  const [source, setSource] = useState(file.text);
  const [generation, setGeneration] = useState(0);
  const [font, setFont] = useState<ScriptFont>(() => info.script?.font ?? editorFont());
  const [history, setHistory] = useState(prompt);
  const [input, setInput] = useState("");
  const [image, setImage] = useState("");
  const [error, setError] = useState("");
  const [pending, setPending] = useState<"file" | "running" | "stopping" | "placing" | null>(null);
  const [confirm, setConfirm] = useState<(() => void) | null>(null);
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
    if (detached) { onRedock?.(); return; }
    if (busy || dirty) { onActivate(); }
    replace(onClose);
  }
  const closeBeforeExit = useEffectEvent(requestClose);
  useLayoutEffect(() => {
    if (!active || !focused || detached) { return; }
    tab?.querySelector("button")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active, focused, detached, generation, tab]);
  useEffect(() => {
    const listener = pythonShell.beforeExit(() => closeBeforeExit());
    listener.catch(reason => setError(String(reason)));
    return () => { void listener.then(stop => stop(), () => {}); };
  }, []);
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

  function dispatch(action: ShellAction)
  {
    switch (action.type) {
      case "source": if (!busy) { setSource(action.value); } break;
      case "input": if (!busy) { setInput(action.value); } break;
      case "font": setFont(action.value); break;
      case "height": setHeight(action.value); break;
      case "expanded": setExpanded(action.value); break;
      case "error": setError(action.value); break;
      case "help": void openWebsite("pythonShell").catch(reason => setError(String(reason))); break;
      case "clear": if (!busy) { setHistory(prompt); setInput(""); setImage(""); } break;
      case "command": case "run": void execute(action.type === "command"); break;
      case "stop": if (pending === "running") { void stop(); } break;
      case "place": if (!detached && !busy && editable && mode === "normal") { void place(); } break;
      case "confirm": setConfirm(null); if (action.value) { confirm?.(); } break;
      case "file":
        if (action.action === "new" || action.action === "open") {
          replace(() => void fileAction(action.action, action.target, action.example ? example : ""));
        } else { void fileAction(action.action); }
        break;
    }
  }

  const filename = file.path.split(/[\\/]/).pop() || file.path;
  const reportTab = useEffectEvent(() => onTabState?.({ name: filename, dirty }));
  useLayoutEffect(() => { reportTab(); }, [filename, dirty]);
  const lastClose = useRef(closeRequest);
  useEffect(() => {
    const previous = lastClose.current;
    lastClose.current = closeRequest;
    if (closeRequest !== undefined && closeRequest > (previous ?? 0)) { closeBeforeExit(); }
  }, [closeRequest]);

  const state: ShellView = {
    mode, path: file.path, source, dirty, generation, font, version: info.version, interpreter: info.path,
    expanded, height, history, input, image, error, pending, confirm: !!confirm, oversized,
    editable, updating: !!info.script,
  };
  usePythonDock(detached, state, dispatch);
  return <>
    {!detached && tab && createPortal(<>
      <button role="tab" className={"editor-tab py-tab" + (active ? " active" : "")} aria-selected={active}
        aria-controls="python-editor" title={file.path} onClick={onActivate}>
        <b aria-hidden="true">&lt;/&gt;</b><span>{filename}</span>
        {dirty && <span className="dirty-dot" aria-label="Unsaved changes" />}
      </button>
      <button type="button" className="py-close" aria-label="Close Python Shell" title="Close Python Shell (Ctrl+W)" onClick={requestClose}>×</button>
    </>, tab)}
    {!detached && <PythonView active={active} focused={focused} menu={menu} state={state} send={dispatch} onClose={requestClose} />}
  </>;
}
