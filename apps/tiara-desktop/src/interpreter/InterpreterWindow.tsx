import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { KeyboardEvent } from "react";
import * as bridge from "../bridge";
import { MenuBar } from "../MenuBar";
import { Dialog } from "../shared/Dialog";
import { handleHelpKey } from "../shared/modal";
import type { AnalysisStatus } from "../analysis";
import type { Snapshot } from "../types";
import { DrawingPreferencesDialog } from "../drawing-preferences/DrawingPreferencesDialog";
import type { DrawingPreferencesInfo } from "../drawing-preferences/types";
import { selectedMemoText } from "../insert-text/copy";
import { TextMemo } from "../insert-text/memo";
import type { TextEntryRange } from "../insert-text/types";
import { initialSearch, InterpreterSearch, matches } from "./InterpreterSearch";
import type { Search } from "./InterpreterSearch";
import { InterpreterSymbols, symbolText } from "./InterpreterSymbols";
import { ComponentValuesDialog } from "./ComponentValuesDialog";
import { NumericalFormatDialog } from "./NumericalFormatDialog";
import "./interpreter.css";

interface Program { source: string }
interface Props
{
  visible: boolean;
  activation: number;
  document: Snapshot;
  analysis: AnalysisStatus;
  generated?: Program;
  helpAvailable: boolean;
  onDraw: (status: AnalysisStatus) => void;
  onApplyValues: (snapshot: Snapshot) => void;
  onClose: () => void;
}

type Replacement = "new" | "open" | Program;
type Scan = { positions: number[]; index: number; shift: number };
const rangeAt = (start: number, end = start): TextEntryRange => ({ start, end, direction: "none" });
const remember = (items: string[], value: string) => value ? [value, ...items.filter(item => item !== value)].slice(0, 10) : items;
const normalize = (source: string) => source.replace(/\r\n?/g, "\n");

function offsetAt(source: string, line: number, column: number)
{
  const lines = source.split("\n");
  const row = Math.min(lines.length, Math.max(line, 1)) - 1;
  const start = lines.slice(0, row).reduce((sum, item) => sum + item.length + 1, 0);
  return start + [...lines[row]].slice(0, Math.max(0, column - 1)).join("").length;
}

export function InterpreterWindow({ visible, activation, document, analysis, generated, helpAvailable, onDraw, onApplyValues, onClose }: Props)
{
  const panel = useRef<HTMLElement>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const [memo, setMemo] = useState(() => new TextMemo());
  const { body: source, range, canUndo, canRedo } = useSyncExternalStore(memo.subscribe, memo.getSnapshot);
  const [saved, setSaved] = useState("");
  const [drawing, setDrawing] = useState<DrawingPreferencesInfo>();
  const [numerical, setNumerical] = useState<bridge.NumericalInfo>();
  const [proposal, setProposal] = useState<bridge.InterpreterProposal>();
  const [preferencesChanged, setPreferencesChanged] = useState(false);
  const [path, setPath] = useState("");
  const [error, setError] = useState("");
  const [result, setResult] = useState("");
  const [status, setStatus] = useState("Editing commands");
  const [showSymbols, setShowSymbols] = useState(false);
  const [symbols, setSymbols] = useState<bridge.InterpreterSymbol[]>();
  const [symbolError, setSymbolError] = useState("");
  const [symbolRevision, setSymbolRevision] = useState(0);
  const [operation, setOperation] = useState("");
  const locked = useRef(false);
  const stopping = useRef<Promise<void> | null>(null);
  const [stopPending, setStopPending] = useState(false);
  const [replacement, setReplacement] = useState<Replacement>();
  const [caret, setCaret] = useState<TextEntryRange>();
  const [searching, setSearching] = useState<"find" | "replace">();
  const [scan, setScan] = useState<Scan>();
  const [search, setSearch] = useState(initialSearch);
  const [terms, setTerms] = useState<string[]>([]);
  const [replacements, setReplacements] = useState<string[]>([]);
  const seen = useRef<Program | undefined>(undefined);
  const deferred = useRef<Program | undefined>(undefined);
  const dirty = saved !== source || preferencesChanged;
  const busy = !!operation || !!drawing || !!numerical || !!proposal;
  const running = operation === "Running…" || operation === "Evaluating…";
  const selected = range.start !== range.end;
  const filename = path.split(/[\\/]/).at(-1) || "noname.ipr";
  const prefix = source.slice(0, range.direction === "backward" ? range.start : range.end);
  const row = prefix.split("\n").length;
  const column = [...prefix.slice(prefix.lastIndexOf("\n") + 1)].length + 1;

  function refreshSymbols() { setSymbolRevision(revision => revision + 1); }
  useLayoutEffect(() =>
  {
    if (!visible || !showSymbols) { return; }
    // Hide the previous sheet's bindings before they can be inserted or painted.
    let active = true;
    setSymbols(undefined);
    setSymbolError("");
    void bridge.interpreterSymbols().then(rows =>
    {
      if (active) { setSymbols(rows); }
    }).catch(reason =>
    {
      if (active) { setSymbolError(String(reason)); }
    });
    window.addEventListener("focus", refreshSymbols);
    return () => { active = false; window.removeEventListener("focus", refreshSymbols); };
  }, [visible, showSymbols, activation, document, analysis, symbolRevision]);

  useEffect(() =>
  {
    if (bridge.native) { void bridge.interpreterDirty(dirty).catch(reason => setError(String(reason))); }
  }, [dirty]);
  useLayoutEffect(() =>
  {
    if (visible) { editor.current?.focus(); }
  }, [visible, activation]);
  // React's onSelect does not report programmatic selections (e.g. assistive tools).
  useLayoutEffect(() =>
  {
    const pane = editor.current!;
    const sync = () =>
    {
      if (!locked.current && pane.value === memo.getSnapshot().body)
      {
        memo.select({ start: pane.selectionStart, end: pane.selectionEnd, direction: pane.selectionDirection });
      }
    };
    pane.addEventListener("select", sync);
    pane.addEventListener("selectionchange", sync);
    return () =>
    {
      pane.removeEventListener("select", sync);
      pane.removeEventListener("selectionchange", sync);
    };
  }, [memo]);
  useLayoutEffect(() =>
  {
    if (!caret || !editor.current) { return; }
    const pane = editor.current;
    pane.focus();
    pane.setSelectionRange(caret.start, caret.end, caret.direction);
    const line = pane.value.slice(0, caret.start).split("\n").length - 1;
    const height = parseFloat(getComputedStyle(pane).lineHeight);
    if (line * height < pane.scrollTop || (line + 2) * height > pane.scrollTop + pane.clientHeight)
    {
      pane.scrollTop = Math.max(0, line * height - pane.clientHeight / 2);
    }
  }, [caret]);
  function select(next: TextEntryRange)
  {
    memo.select(next);
    setCaret({ ...next });
  }
  function edited()
  {
    setError(""); setResult(""); setStatus("Editing commands");
  }
  function install(body: string, location = "")
  {
    const text = normalize(body);
    const next = new TextMemo(text);
    setSaved(location ? text : "");
    setPreferencesChanged(false);
    setPath(location);
    setMemo(next);
    setCaret(next.getSnapshot().range);
    edited();
  }
  async function perform(label: string, action: () => Promise<void>)
  {
    if (locked.current) { return; }
    locked.current = true;
    setError("");
    setOperation(label);
    try { await action(); }
    catch (reason) { setError(String(reason)); }
    finally { locked.current = false; setOperation(""); }
  }
  async function save(as: boolean)
  {
    const location = await bridge.saveInterpreter(source, as);
    if (!location) { return false; }
    setSaved(source); setPreferencesChanged(false); setPath(location); setStatus("Saved");
    return true;
  }
  function saveFile(as: boolean)
  {
    void perform("Saving…", async () => { await save(as); });
  }
  function replace(action: Replacement, saveFirst = false)
  {
    setReplacement(undefined);
    void perform(action === "open" ? "Opening…" : "Preparing editor…", async () =>
    {
      if (saveFirst && !(await save(false))) { return; }
      if (action === "open")
      {
        const file = await bridge.openInterpreter();
        if (file) { install(file.source, file.path); }
        return;
      }
      await bridge.newInterpreter();
      install(action === "new" ? "" : action.source);
    });
  }
  function request(action: Replacement)
  {
    if (locked.current) { return; }
    if (dirty) { setReplacement(action); }
    else { replace(action); }
  }
  // Serialize translation behind any native file picker or run. A delayed
  // result must never silently discard the document the user just opened.
  useEffect(() =>
  {
    if (!generated || generated === seen.current || !visible) { return; }
    if (busy || locked.current || replacement || searching || scan)
    {
      deferred.current = generated;
      return;
    }
    seen.current = generated;
    if (deferred.current === generated || dirty) { setReplacement(generated); }
    else { replace(generated); }
    deferred.current = undefined;
  }, [generated, visible, busy, replacement, searching, scan, dirty]);

  function execute(evaluate: boolean, menu = false)
  {
    const partial = evaluate && selected;
    const program = partial ? source.slice(range.start, range.end) : source;
    void perform(evaluate ? "Evaluating…" : "Running…", async () =>
    {
      setResult("");
      setStatus("Editing commands");
      try
      {
        const answer = await bridge.runInterpreter(program, evaluate);
        const diagnostic = answer.diagnostic;
        if (diagnostic)
        {
          const at = (partial ? range.start : 0) + offsetAt(program, diagnostic.line, diagnostic.column);
          const before = source.slice(0, at);
          const line = before.split("\n").length;
          const col = [...before.slice(before.lastIndexOf("\n") + 1)].length + 1;
          setError("Line " + line + ", column " + col + " · " + diagnostic.message);
          select(rangeAt(at));
        }
        else
        {
          if (menu) { select(rangeAt(source.lastIndexOf("\n") + 1)); }
          // The modal result window restores focus to the program when it closes.
          editor.current?.focus();
          if (showSymbols) { refreshSymbols(); }
          if (answer.analysis?.result) { onDraw(answer.analysis); }
          if (!evaluate && !stopping.current && answer.proposal?.changes.length) { setProposal(answer.proposal); }
        }
        setResult(answer.output);
        setStatus(stopping.current ? "Stopped" : diagnostic ? "Execution failed" : evaluate ? "Evaluated" : "Successfully compiled");
      }
      finally
      {
        if (stopping.current) { await stopping.current; }
        stopping.current = null; setStopPending(false);
      }
    });
  }
  function stop()
  {
    if (!running || stopping.current) { return; }
    setStopPending(true);
    stopping.current = bridge.stopInterpreter().catch(reason =>
    {
      setError(String(reason)); stopping.current = null; setStopPending(false);
    });
  }
  function history(redo: boolean)
  {
    if (redo ? memo.redo() : memo.undo()) { edited(); setCaret(memo.getSnapshot().range); }
  }
  function remove()
  {
    if (selected) { memo.replace(memo.getSnapshot(), ""); edited(); setCaret(memo.getSnapshot().range); }
  }
  function insertSymbol(symbol: bridge.InterpreterSymbol)
  {
    memo.replace(memo.getSnapshot(), symbolText(symbol));
    edited();
    setCaret(memo.getSnapshot().range);
  }
  function clipboard(action: "cut" | "copy" | "paste")
  {
    if (action !== "paste" && !selected) { return; }
    const captured = memo.getSnapshot();
    void perform("Clipboard…", async () =>
    {
      if (action === "paste")
      {
        const value = await navigator.clipboard.readText();
        if (!value) { return; }
        memo.replace(captured, normalize(value));
      }
      else
      {
        await navigator.clipboard.writeText(selectedMemoText(source, range));
        if (action === "copy") { editor.current?.focus(); return; }
        memo.replace(captured, "");
      }
      edited(); setCaret(memo.getSnapshot().range);
    });
  }
  function find(parameters: Search, replaceMode = false)
  {
    setSearching(undefined);
    setTerms(previous => remember(previous, parameters.term));
    if (replaceMode) { setReplacements(previous => remember(previous, parameters.replacement)); }
    const positions = matches(source, range, parameters);
    if (!positions.length)
    {
      setStatus("No match");
      select(rangeAt(parameters.backward ? range.start : range.end));
      return;
    }
    const start = positions[0];
    select(rangeAt(start, start + parameters.term.length));
    setStatus("Match found");
    if (replaceMode) { setScan({ positions, index: 0, shift: 0 }); }
  }
  function again()
  {
    if (search.term) { find({ ...search, backward: false, caret: true }); }
  }
  function confirm(answer: "yes" | "no" | "all")
  {
    if (!scan) { return; }
    const { positions, index } = scan;
    let shift = scan.shift;
    if (answer === "all")
    {
      // Avoid allocating an expansion that cannot fit in a native IPR file.
      const delta = search.replacement.length - search.term.length;
      if (source.length + (positions.length - index) * delta > 4 * 1024 * 1024)
      {
        setError("Replacing all matches would exceed the 4 MiB program limit.");
        setScan(undefined);
        return;
      }
      const remaining = positions.slice(index).map(at => at + shift);
      if (search.backward) { remaining.reverse(); }
      const parts: string[] = [];
      let cursor = 0;
      for (const at of remaining)
      {
        parts.push(source.slice(cursor, at), search.replacement);
        cursor = at + search.term.length;
      }
      parts.push(source.slice(cursor));
      const after = search.backward ? remaining[0] + search.replacement.length :
        remaining[remaining.length - 1] + (remaining.length - 1) * delta + search.replacement.length;
      memo.input(parts.join(""), rangeAt(after));
      edited(); setCaret(rangeAt(after));
      setScan(undefined);
      return;
    }
    if (answer === "yes")
    {
      memo.replace(memo.getSnapshot(), search.replacement);
      edited();
      setCaret(memo.getSnapshot().range);
      if (!search.backward) { shift += search.replacement.length - search.term.length; }
    }
    if (index + 1 >= positions.length) { setScan(undefined); return; }
    const start = positions[index + 1] + shift;
    setScan({ positions, index: index + 1, shift });
    select(rangeAt(start, start + search.term.length));
  }
  function help()
  {
    if (helpAvailable) { void perform("Opening help…", bridge.helpInterpreter); }
  }
  function preferences()
  {
    void perform("Opening drawing preferences…", async () =>
    {
      const info = await bridge.openInterpreterDrawing();
      editor.current?.focus();
      setDrawing(info);
    });
  }
  function numericalFormat()
  {
    void perform("Opening numerical settings…", async () =>
    {
      const info = await bridge.openNumericalFormat();
      editor.current?.focus();
      setNumerical(info);
    });
  }
  function shortcut(event: KeyboardEvent<HTMLElement>)
  {
    event.stopPropagation();
    handleHelpKey(event, busy ? undefined : help);
    if (event.defaultPrevented || event.nativeEvent.isComposing || event.altKey) { return; }
    const key = event.key.toLowerCase();
    const ctrl = event.ctrlKey || event.metaKey;
    if (ctrl && (event.target === editor.current || event.target === output.current) && ["x", "c", "v"].includes(key))
    {
      // The WebView owns native text clipboard shortcuts and permission prompts.
      return;
    }
    const actions: Record<string, () => void> = ctrl ? {
      n: () => request("new"), o: () => request("open"), s: () => saveFile(event.shiftKey),
      a: () => select(rangeAt(0, source.length)), z: () => history(event.shiftKey), y: () => history(true),
      x: () => clipboard("cut"), c: () => clipboard("copy"), v: () => clipboard("paste"),
      delete: remove, f: () => setSearching("find"), r: () => setSearching("replace"),
    } : { f9: () => execute(false, true), f3: again, escape: onClose };
    if (!Object.hasOwn(actions, key)) { return; }
    event.preventDefault();
    if (busy) { if (key === "escape") { stop(); } return; }
    actions[key]();
  }
  const output = useRef<HTMLPreElement>(null);
  const [position, setPosition] = useState(() => ({ x: 32, y: Math.max(12, window.innerHeight - 530) }));
  const drag = useRef<{ id: number; x: number; y: number } | null>(null);
  function move(x: number, y: number)
  {
    const box = panel.current!.getBoundingClientRect();
    setPosition({ x: Math.max(0, Math.min(window.innerWidth - box.width, x)),
      y: Math.max(0, Math.min(window.innerHeight - box.height, y)) });
  }
  useEffect(() =>
  {
    if (!visible) { return; }
    const fit = () =>
    {
      const box = panel.current!.getBoundingClientRect();
      move(box.left, box.top);
    };
    const observer = new ResizeObserver(fit);
    observer.observe(panel.current!);
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [visible]);

  return <><section ref={panel} hidden={!visible} className={"interpreter-window island" + (showSymbols ? " with-symbols" : "")}
    role="dialog" aria-modal="false" aria-label="Interpreter" aria-busy={busy}
    style={{ left: position.x, top: position.y }} onKeyDown={shortcut}>
    <header tabIndex={0} aria-label="Move Interpreter" onPointerDown={event =>
    {
      if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
      event.preventDefault();
      event.currentTarget.focus();
      drag.current = { id: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
      event.currentTarget.setPointerCapture(event.pointerId);
    }} onPointerMove={event =>
    {
      if (drag.current?.id === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); }
    }} onLostPointerCapture={() => { drag.current = null; }} onKeyDown={event =>
    {
      if (event.target !== event.currentTarget) { return; }
      const delta = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
      if (delta) { event.preventDefault(); move(position.x + delta[0], position.y + delta[1]); }
    }}>
      <h2>Interpreter</h2><span title={path}>{filename}{dirty && " *"}</span>
      <button type="button" aria-label="Close Interpreter" disabled={busy} onClick={onClose}>×</button>
    </header>
    <div className="interpreter-tools" role="toolbar" aria-label="Interpreter tools">
      <MenuBar label="Interpreter menu" menus={[
        { id: "mFile", label: "File", accelerator: 0, items: [
          { id: "miNew", label: "New", shortcut: "Ctrl+N", disabled: busy, run: () => request("new") },
          { id: "miOpen", label: "Open…", shortcut: "Ctrl+O", disabled: busy, run: () => request("open") },
          { id: "miSave", label: "Save", shortcut: "Ctrl+S", disabled: busy, run: () => saveFile(false) },
          { id: "miSaveAs", label: "Save As…", shortcut: "Ctrl+Shift+S", disabled: busy, run: () => saveFile(true) },
          { id: "miClose", label: "Close Interpreter", disabled: busy, run: onClose },
        ] },
        { id: "mEdit", label: "Edit", accelerator: 0, items: [
          { id: "miUndo", label: "Undo", shortcut: "Ctrl+Z", disabled: busy || !canUndo, run: () => history(false) },
          { label: "Redo", shortcut: "Ctrl+Y", disabled: busy || !canRedo, run: () => history(true) },
          { id: "miCut", label: "Cut", shortcut: "Ctrl+X", disabled: busy || !selected, run: () => clipboard("cut") },
          { id: "miCopy", label: "Copy", shortcut: "Ctrl+C", disabled: busy || !selected, run: () => clipboard("copy") },
          { id: "miPaste", label: "Paste", shortcut: "Ctrl+V", disabled: busy, run: () => clipboard("paste") },
          { id: "miDelete", label: "Delete", shortcut: "Ctrl+Delete", disabled: busy || !selected, run: remove },
          { id: "miSelectAll", label: "Select All", shortcut: "Ctrl+A", disabled: busy, run: () => select(rangeAt(0, source.length)) },
          { id: "miSymbols", label: "Symbols", checked: showSymbols, disabled: busy, run: () => setShowSymbols(!showSymbols) },
          { id: "miFind", label: "Find…", shortcut: "Ctrl+F", disabled: busy, run: () => setSearching("find") },
          { id: "miSearchAgain", label: "Search Again", shortcut: "F3", disabled: busy || !search.term, run: again },
          { id: "miReplace", label: "Replace…", shortcut: "Ctrl+R", disabled: busy, run: () => setSearching("replace") },
        ] },
        { id: "mRun", label: "Run", accelerator: 0, items: [
          { id: "miRun", label: "Run", shortcut: "F9", disabled: busy, run: () => execute(false, true) },
          { label: "Evaluate", disabled: busy, run: () => execute(true) },
          { label: "Stop", disabled: !running || stopPending, run: stop },
        ] },
        { id: "miSettings", label: "Settings", accelerator: 0, items: [
          { id: "miNumericalFormat", label: "Numerical format & Precisions…", accelerator: 0, disabled: busy, run: numericalFormat },
          { id: "miDrawing", label: "Drawing Preferences…", accelerator: 0, disabled: busy, run: preferences },
        ] },
      ]} />
      <span className="interpreter-divider" />
      <button type="button" data-command-id="sbFileNew" disabled={busy} onClick={() => request("new")}>New</button>
      <button type="button" data-command-id="sbFileOpen" disabled={busy} onClick={() => request("open")}>Open…</button>
      <button type="button" data-command-id="sbFileSave" disabled={busy} onClick={() => saveFile(false)}>Save</button>
      <button type="button" disabled={busy} onClick={() => saveFile(true)}>Save As…</button>
      <span className="toolbar-spacer" />
      <button type="button" data-command-id="sbSymbols" title="Show circuit variables and analysis functions"
        aria-expanded={showSymbols} disabled={busy} onClick={() => setShowSymbols(!showSymbols)}>Symbols</button>
      <button type="button" data-command-id="sbRun" title="Run the program (F9)" disabled={busy} onClick={() => execute(false)}>Run</button>
      <button type="button" title="Evaluate the selection or the whole expression" disabled={busy} onClick={() => execute(true)}>Evaluate</button>
      <button type="button" disabled={!running || stopPending} onClick={stop}>Stop</button>
      <button type="button" data-command-id="miHelp" disabled={busy || !helpAvailable} onClick={help}
        title={helpAvailable ? "Open the TIARA wiki (F1)" : "Help is unavailable."}>Help</button>
    </div>
    <div className="interpreter-source">
      <div aria-hidden="true" className="interpreter-gutter">{source.split("\n").map((_, index) => index + 1).join("\n")}</div>
      <textarea ref={editor} aria-label="Interpreter source" spellCheck={false} autoCorrect="off" autoCapitalize="off"
        wrap="off" readOnly={busy} value={source} placeholder="Enter a program and press F9 to run it."
        onScroll={event => { event.currentTarget.previousElementSibling!.scrollTop = event.currentTarget.scrollTop; }}
        onChange={event =>
        {
          const pane = event.currentTarget;
          memo.input(pane.value, { start: pane.selectionStart, end: pane.selectionEnd, direction: pane.selectionDirection });
          edited();
        }} />
    </div>
    <section className="interpreter-output" aria-label="Interpreter output">
      <h3>Output</h3>
      <pre ref={output} tabIndex={0}>{result}</pre>
      {error && <div role="alert">{error}</div>}
    </section>
    {showSymbols && <aside className="interpreter-symbol-panel" aria-label="Symbol table">
      <div>
        <h3 title={document.name}>{document.name || "Active circuit"}</h3>
        <button type="button" disabled={busy} onClick={refreshSymbols}>Refresh</button>
      </div>
      {symbolError ? <p role="alert">{symbolError}</p> : symbols ?
        <InterpreterSymbols symbols={symbols} disabled={busy} onInsert={insertSymbol} /> : <p>Loading symbols…</p>}
    </aside>}
    <footer><span role="status">{stopPending ? "Stopping…" : operation || status}</span>
      <span className="toolbar-spacer" /><span>{dirty ? "Modified" : ""}</span><span>Line {row}, column {column}</span>
    </footer>
  </section>
  {visible && drawing && <DrawingPreferencesDialog interpreter initial={drawing} changePreferences={bridge.changeInterpreterDrawing}
    onClose={accepted =>
    {
      setDrawing(undefined);
      if (accepted) { setPreferencesChanged(true); setStatus("Drawing preferences updated"); }
    }} />}
  {visible && numerical && <NumericalFormatDialog initial={numerical} onClose={() => setNumerical(undefined)}
    onChanged={() =>
    {
      setPreferencesChanged(true);
      setResult("");
      setStatus("Numerical settings updated");
      if (showSymbols) { refreshSymbols(); }
    }} />}
  {visible && proposal && <ComponentValuesDialog proposal={proposal} onCancel={() => setProposal(undefined)}
    onApply={snapshot =>
    {
      onApplyValues(snapshot);
      setProposal(undefined);
      setStatus("Component values applied");
      if (showSymbols) { refreshSymbols(); }
    }} />}
  {visible && replacement && <Dialog title="Replace Interpreter program?" busy={busy} error="" showHelp={false}
    helpAvailable={false} initialFocus="footer button[type=button]" onCancel={() => setReplacement(undefined)}
    onSubmit={() => replace(replacement)} submitLabel={dirty ? "Discard changes" : "Replace"}
    actions={dirty && <button type="button" onClick={() => replace(replacement, true)}>Save first</button>}>
    <p>{dirty && filename + " has unsaved changes. "}{replacement === "new" ? "Start a new program?" :
      replacement === "open" ? "Open another program?" : "Use the program generated by the Equation Editor?"}</p>
  </Dialog>}
  {visible && searching && <InterpreterSearch initial={search} terms={terms} replacements={replacements}
    replace={searching === "replace"} onSubmit={parameters =>
    {
      setSearch(parameters);
      find(parameters, searching === "replace");
    }}
    onCancel={() => setSearching(undefined)} />}
  {visible && scan && <Dialog title="Replace this match?" showHelp={false} helpAvailable={false} busy={false} error=""
    onCancel={() => setScan(undefined)} onSubmit={() => confirm("yes")} submitLabel="Yes"
    actions={<><button type="button" onClick={() => confirm("no")}>No</button>
      <button type="button" onClick={() => confirm("all")}>Yes to all</button></>}>
    <p>Replace “{source.slice(range.start, range.end)}” with “{search.replacement}”?</p>
  </Dialog>}</>;
}
