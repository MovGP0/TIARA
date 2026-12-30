import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { MenuBar } from "../MenuBar";
import { EditorSettings } from "./EditorSettings";
import { TerminalSplit } from "./TerminalSplit";
import { Dialog } from "../shared/Dialog";
import { trapFocus, useModal } from "../shared/modal";
import { ScriptEditor } from "./ScriptEditor";
import type { FileAction, PythonMode, ShellAction, ShellView } from "./types";
import "./python-shell.css";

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

interface Props {
  state: ShellView;
  send: (action: ShellAction) => void;
  active: boolean;
  focused: boolean;
  menu: HTMLElement | null;
  onClose: () => void;
  floating?: boolean;
}

export function PythonView({ state, send, active, focused, menu, onClose, floating }: Props)
{
  const { mode, path, source, dirty, generation, font, version, interpreter, expanded, height,
    history, input, image, error, pending, confirm, oversized, editable, updating } = state;
  const pane = useRef<HTMLElement>(null);
  const terminal = useRef<HTMLTextAreaElement>(null);
  const [settings, setSettings] = useState(false);
  const [enlarged, setEnlarged] = useState(false);
  const python = mode === "normal";
  const running = pending === "running" || pending === "stopping";
  const busy = !!pending;

  useLayoutEffect(() => {
    // Clicking the terminal in a secondary split also activates its group.
    // Keep the clicked control focused instead of redirecting it to the code.
    if (active && focused && !pane.current?.contains(document.activeElement)) {
      pane.current?.querySelector<HTMLTextAreaElement>(".py-code textarea")?.focus();
    }
  }, [active, focused, generation]);
  useLayoutEffect(() => {
    const field = terminal.current!;
    field.setSelectionRange(field.value.length, field.value.length);
    field.scrollTop = field.scrollHeight;
  }, [history, running, expanded, active]);

  function clear()
  {
    send({ type: "clear" });
    terminal.current?.focus();
  }

  function fileAction(action: FileAction, target?: PythonMode, example?: boolean) {
    send({ type: "file", action, target, example });
  }
  function execute(command: boolean) { send({ type: command ? "command" : "run" }); }
  function stop() { send({ type: "stop" }); }
  function help() { send({ type: "help" }); }
  function setExpanded(value: boolean) { send({ type: "expanded", value }); }
  function setError(value: string) { send({ type: "error", value }); }
  function selectAll() { terminal.current?.focus(); terminal.current?.select(); }
  function copy()
  {
    selectAll();
    if (!navigator.clipboard) { setError("Clipboard unavailable. Press Ctrl+C to copy the selection."); return; }
    void navigator.clipboard.writeText(history + input).catch(reason => setError(String(reason)));
  }

  const shortcut = useEffectEvent((event: KeyboardEvent) => {
    if (!active || !focused || event.defaultPrevented || event.isComposing || event.altKey || document.querySelector("dialog[open]")) { return; }
    if (event.key === "F1") { event.preventDefault(); if (!event.repeat) { help(); } return; }
    if (event.key === "F5") {
      event.preventDefault();
      if (!event.repeat) { execute(false); }
    }
    if (event.ctrlKey || event.metaKey) {
      const key = event.key.toLowerCase();
      if (!["n", "s", "o", "w", ","].includes(key)) { return; }
      event.preventDefault();
      if (busy || event.repeat) { return; }
      if (key === "w") { onClose(); return; }
      if (key === ",") { setSettings(true); return; }
      if (key === "s") { fileAction(event.shiftKey ? "saveAs" : "save"); }
      else { fileAction(key === "n" ? "new" : "open"); }
    }
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => shortcut(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  const menus = <MenuBar menus={[
      { label: "File", items: [
        { label: "New script", shortcut: "Ctrl+N", disabled: busy, run: () => fileAction("new") },
        { label: "Open…", shortcut: "Ctrl+O", disabled: busy, run: () => fileAction("open") },
        { label: "Save", shortcut: "Ctrl+S", disabled: busy || oversized, run: () => fileAction("save") },
        { label: "Save as…", shortcut: "Ctrl+Shift+S", disabled: busy || oversized, run: () => fileAction("saveAs") },
        { label: floating ? "Dock in main window" : "Close tab", shortcut: "Ctrl+W", run: onClose },
      ] },
      { label: "View", items: [
        { label: "Terminal", checked: expanded, run: () => setExpanded(!expanded) },
        { label: "Editor settings…", shortcut: "Ctrl+,", run: () => setSettings(true) },
      ] },
      { label: "Run", items: [
        { label: "Run script", shortcut: "F5", disabled: busy || oversized || !source.trim(), run: () => execute(false) },
        { label: "Stop", disabled: pending !== "running", run: () => stop() },
      ] },
      { label: "Help", items: [{ label: "Python Shell", shortcut: "F1", run: help }] },
    ]} />;
  return <>
    {active && focused && menu && createPortal(menus, menu)}
    <section ref={pane} className="python-shell" role="tabpanel" aria-label="Python Shell" id="python-editor" hidden={!active}>
      <div className="py-controls py-files">
        {!menu && menus}
        {running ? <button className="primary" type="button" disabled={pending === "stopping"} onClick={() => stop()}>Stop</button> :
          <button className="primary" type="button" disabled={busy || oversized || !source.trim()}
            onClick={() => execute(false)}><span aria-hidden="true">▶ </span>Run <kbd>F5</kbd></button>}
        <select disabled={busy} aria-label="Mode" value={mode} onChange={event => {
          const next = event.target.value as PythonMode;
          fileAction("new", next);
        }}>
          <option value="normal">Python</option>
          <option value="nodalSolver">Nodal solver</option>
          <option value="nodalResistance">Nodal resistance</option>
        </select>
        <button type="button" disabled={busy || oversized} title="Ctrl+S" onClick={() => fileAction("save")}>Save</button>
        {python && !floating && <button type="button" disabled={busy || !editable || !source.trim() || oversized}
          onClick={() => send({ type: "place" })}>{updating ? "Update schematic" : "Place on schematic"}</button>}
        <span className="toolbar-spacer" />
        {python && <button disabled={busy} className="py-example" type="button" onClick={() => fileAction("new", mode, true)}>
          Voltage divider example
        </button>}
        <button type="button" title="Editor settings (Ctrl+,)" onClick={() => setSettings(true)}>Settings</button>
      </div>
      <div className="py-split">
        <ScriptEditor key={generation} language={python ? "python" : undefined} font={font} filename={path} dirty={dirty} value={source} onChange={value => send({ type: "source", value })} busy={busy} />
        <TerminalSplit expanded={expanded} height={height} onResize={value => send({ type: "height", value })}>
          <div className="py-controls py-output">
            <h3>Terminal</h3>
            <span role="status">{running ? pending === "stopping" ? "Stopping…" : "Running · 60 s limit" : "Each command runs in a new process."}</span>
            {expanded && <><button type="button" disabled={busy} onClick={clear}>Clear</button>
            <button type="button" onClick={selectAll}>Select all</button>
            <button type="button" onClick={copy}>Copy all</button>
            <button type="button" disabled={busy} onClick={() => fileAction("terminal")}>Save output…</button></>}
            <button type="button" onClick={() => setExpanded(!expanded)} aria-expanded={expanded}
              aria-label={expanded ? "Collapse terminal" : "Expand terminal"}>{expanded ? "⌄" : "⌃"}</button>
          </div>
          <div className="py-terminal" hidden={!expanded}>
            <textarea ref={terminal} aria-label="Terminal" spellCheck={false} readOnly={busy}
              style={{ fontFamily: font.family + ", monospace", fontSize: font.size }}
              value={history + input} onChange={event => {
                if (event.target.value.startsWith(history)) { send({ type: "input", value: event.target.value.slice(history.length) }); }
              }}
              onKeyDown={event => {
                if (busy || event.nativeEvent.isComposing) { return; }
                const field = event.currentTarget;
                if (field.selectionStart === history.length && field.selectionEnd === history.length &&
                  (event.key === "Backspace" || event.key === "ArrowLeft") && !event.shiftKey) { event.preventDefault(); }
                if (event.key === "Enter" && !event.shiftKey) {
                  event.preventDefault();
                  if (event.currentTarget.selectionStart >= history.length && !event.repeat) { execute(true); }
                }
              }} />
            {image && <button className="py-thumbnail" type="button" onClick={() => setEnlarged(true)}
              title="Enlarge PyImage.png"><img src={image} alt="Python result" /></button>}
          </div>
        </TerminalSplit>
      </div>
      <div className="py-notice"><span className="py-version" title={interpreter}>{version}</span><span>{python ? "Run only trusted code. Scripts have access to your files." :
        "CSV input requires the configured " + (mode === "nodalSolver" ? "nodal solver." : "nodal resistance tool.")}</span>{floating ? <span>Dock to place on the schematic.</span> : !editable && <span>Activate the original editable sheet to place this script.</span>}</div>
      {(oversized || error) && <p className="dialog-error" role="alert">{oversized ? "The source exceeds 1 MiB." : error}</p>}
      {settings && <EditorSettings font={font} onApply={value => send({ type: "font", value })} onClose={() => setSettings(false)} />}
      {confirm && <Dialog title="Discard unsaved changes?" busy={false} showHelp={false} helpAvailable={false}
        initialFocus="footer button:not(.primary)" submitLabel="Discard changes" onCancel={() => send({ type: "confirm", value: false })}
        onSubmit={() => send({ type: "confirm", value: true })} error="">
        <p>Changes to {path} will be lost. Cancel to save them first.</p>
      </Dialog>}
      {enlarged && <ResultViewer image={image} onClose={() => setEnlarged(false)} />}
    </section>
  </>;
}
