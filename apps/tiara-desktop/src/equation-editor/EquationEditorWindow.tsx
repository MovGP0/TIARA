import { useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { PointerEvent } from "react";
import { equationCapabilities, exportEquationMathcad, native, prepareResultText, translateEquation, type EquationCapabilities } from "../bridge";
import { initialResultText } from "../analysis-results/resultText";
import type { EquationText } from "../formatted-text/types";
import { EquationSettings } from "../insert-text/EquationSettings";
import { prepareEquationSource } from "../insert-text/files";
import { formatResult } from "../insert-text/autoformat";
import { StyledDrawing } from "../insert-text/StyledDrawing";
import { selectedMemoText } from "../insert-text/copy";
import { prepareMemoPaste } from "../insert-text/paste";
import { textHistoryShortcut } from "../insert-text/menu";
import { TextMemo } from "../insert-text/memo";
import type { TextEntryRange } from "../insert-text/types";
import { MenuBar } from "../MenuBar";
import { exportDrawing, nativeCopy, pictureFormats } from "./artwork";
import { Dialog } from "../shared/Dialog";
import { handleHelpKey } from "../shared/modal";
import { svgClipboardImage } from "../svgClipboard";
import type { TextProperties } from "../types";
import "./equation-editor.css";

const templates = [
  ["Fraction", "EEFractBtn", "insertFraction"], ["Exponent", "EEExponBtn", "insertExponent"],
  ["Index", "EEIndxBtn", "insertIndex"], ["Special character", "EESpecBtn", "insertSpecialCharacter"],
  ["Symbol", "EESymbolBtn", "insertSymbol"], ["Anchor", "EEAnchorBtn", "insertAnchor"],
] as const;

function selection(pane: HTMLTextAreaElement): TextEntryRange
{
  return { start: pane.selectionStart, end: pane.selectionEnd, direction: pane.selectionDirection };
}

/** Reuse the diagram renderer to copy the complete drawing, including offscreen runs. */
async function drawingFrame(svg: SVGSVGElement)
{
  if (svg.querySelector('[data-equation-text][visibility="hidden"], [data-equation-error]'))
  {
    throw new Error("Wait for the formatted equation to finish drawing before copying.");
  }
  return svgClipboardImage(svg.cloneNode(true) as SVGSVGElement, () => svg.viewBox.baseVal);
}

async function equationImage(frame: Uint8Array): Promise<Blob>
{
  const dimensions = new DataView(frame.buffer);
  const canvas = document.createElement("canvas");
  canvas.width = dimensions.getUint32(0, true);
  canvas.height = dimensions.getUint32(4, true);
  const context = canvas.getContext("2d");
  if (!context) { throw new Error("Cannot draw the equation for the clipboard."); }
  const image = context.createImageData(canvas.width, canvas.height);
  image.data.set(frame.subarray(8, 8 + image.data.length));
  context.putImageData(image, 0, 0);
  return new Promise((resolve, reject) => canvas.toBlob((blob) =>
    blob ? resolve(blob) : reject(new Error("Cannot encode the equation as PNG.")), "image/png"));
}

interface Props
{
  visible: boolean;
  activation: number;
  resultAvailable: boolean;
  result?: { expression: string };
  onProgram: (program: string) => void;
  onHelp?: () => Promise<void>;
  onOpenFile?: () => Promise<string | null>;
  onSaveFile?: (source: string) => Promise<boolean>;
  onReadResult: () => Promise<string | null>;
  onFocusSheet: () => void;
  onClose: () => void;
}

export function EquationEditorWindow({ visible, activation, resultAvailable, result, onProgram, onHelp, onOpenFile, onSaveFile, onReadResult, onFocusSheet, onClose }: Props)
{
  const title = useId();
  const ref = useRef<HTMLElement>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const view = useRef<HTMLDivElement>(null);
  const [preview, setPreview] = useState<EquationText>();
  const [properties, setProperties] = useState<TextProperties>();
  const [capabilities, setCapabilities] = useState<EquationCapabilities>();
  useEffect(() =>
  {
    if (!native || !visible) { return; }
    let mounted = true;
    void equationCapabilities().then(value => { if (mounted) { setCapabilities(value); } })
      .catch(() => { if (mounted) { setCapabilities(undefined); } });
    return () => { mounted = false; };
  }, [visible, activation]);
  const [settings, setSettings] = useState(false);
  const [keepResults, setKeepResults] = useState(false);
  const [memo, setMemo] = useState(() => new TextMemo("", "Tina"));
  const { body: source } = useSyncExternalStore(memo.subscribe, memo.getSnapshot);
  const [checkpoint, setCheckpoint] = useState("");
  const [caret, setCaret] = useState<TextEntryRange>();
  const [replacement, setReplacement] = useState<"new" | "open" | null>(null);
  const [mode, setMode] = useState<"edit" | "view">("edit");
  const [operation, setOperation] = useState<string | null>(null);
  const loading = operation !== null;
  const operationInProgress = useRef(false);
  const [error, setError] = useState("");
  const displayedResult = useRef<Props["result"]>(undefined);
  const generated = useRef<{ body: string; userText: string }>(undefined);
  useEffect(() =>
  {
    if (!result || displayedResult.current === result || loading || replacement || settings) { return; }
    displayedResult.current = result;
    // Replace generated lines only. Preserve unsaved edits preceding them,
    // even after several consecutive runs with retention turned off.
    const userText = source === checkpoint ? "" : generated.current?.body === source ? generated.current.userText : source;
    const prefix = keepResults ? source : userText;
    let text: string;
    try
    {
      text = prepareEquationSource(prefix + (prefix && !prefix.endsWith("\n") ? "\n" : "") + formatResult(result.expression));
    }
    catch (reason) { setError(String(reason)); return; }
    generated.current = { body: text, userText };
    edit(text, text.length);
    showPreview(text);
  }, [result, loading, replacement, source, settings, checkpoint, keepResults]);
  const [position, setPosition] = useState(() => ({ x: Math.max(12, window.innerWidth - 800), y: 80 }));
  const drag = useRef<{ pointer: number; x: number; y: number } | null>(null);
  useLayoutEffect(() =>
  {
    if (!caret) { return; }
    editor.current?.focus();
    editor.current?.setSelectionRange(caret.start, caret.end, caret.direction);
  }, [caret]);
  useEffect(() =>
  {
    if (visible) { (mode === "edit" ? editor.current : view.current)?.focus(); }
  }, [visible, activation, mode]);
  useEffect(() =>
  {
    const fit = () =>
    {
      const box = ref.current?.getBoundingClientRect();
      if (!box?.width) { return; }
      setPosition((current) => ({ x: Math.max(0, Math.min(window.innerWidth - box.width, current.x)),
        y: Math.max(0, Math.min(window.innerHeight - box.height, current.y)) }));
    };
    const observer = new ResizeObserver(fit);
    if (ref.current) { observer.observe(ref.current); }
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, []);
  function move(x: number, y: number)
  {
    const box = ref.current?.getBoundingClientRect();
    setPosition({ x: Math.max(0, Math.min(window.innerWidth - (box?.width ?? 740), x)),
      y: Math.max(0, Math.min(window.innerHeight - (box?.height ?? 360), y)) });
  }
  function startMove(event: PointerEvent<HTMLElement>)
  {
    if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault(); event.currentTarget.focus();
    drag.current = { pointer: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  function setDocument(text: string)
  {
    const next = new TextMemo(text, "Tina");
    generated.current = undefined;
    setMemo(next); setCheckpoint(text); setError(""); setMode("edit");
    setCaret(next.getSnapshot().range);
  }
  async function runOperation(status: string, run: () => Promise<void>)
  {
    if (operationInProgress.current) { return; }
    operationInProgress.current = true; setOperation(status); setError("");
    try { await run(); }
    catch (reason) { setError(String(reason)); }
    finally { operationInProgress.current = false; setOperation(null); }
  }
  function help()
  {
    if (!loading && onHelp) { void runOperation("Opening help…", onHelp); }
  }
  function replaceDocument(action: "new" | "open")
  {
    if (operationInProgress.current) { return; }
    if (action === "new") { setDocument(""); return; }
    if (!onOpenFile) { return; }
    void runOperation("Opening equation…", async () =>
    {
      const text = await onOpenFile();
      if (text === null) { return; }
      if (mode === "view")
      {
        const content = text ? await prepareResultText({ ...initialResultText, format: "Tina", body: text }) : undefined;
        setDocument(text);
        setPreview(content);
        setMode("view");
        setCaret(undefined);
      }
      else { setDocument(text); }
    });
  }
  function requestReplacement(action: "new" | "open")
  {
    if (operationInProgress.current || replacement || (action === "open" && !onOpenFile)) { return; }
    if (source !== checkpoint) { setReplacement(action); }
    else { replaceDocument(action); }
  }
  function saveDocument()
  {
    if (!onSaveFile) { return; }
    void runOperation("Saving equation…", async () =>
    {
      if (await onSaveFile(source)) { setCheckpoint(source); }
    });
  }
  function edit(text: string, offset: number)
  {
    const cursor: TextEntryRange = { start: offset, end: offset, direction: "none" };
    memo.input(text, cursor);
    setMode("edit");
    setCaret(cursor);
    setError("");
  }
  function insertTemplate(action: typeof templates[number][2])
  {
    const pane = editor.current;
    if (!pane || mode !== "edit" || operationInProgress.current) { return; }
    // The six template commands preserve selected text and insert at SelStart.
    try
    {
      memo.select(selection(pane));
      memo[action]();
      setError("");
      setCaret(memo.getSnapshot().range);
    }
    catch (reason) { setError(String(reason)); pane.focus(); }
  }
  function showPreview(body: string)
  {
    void runOperation("Formatting equation…", async () =>
    {
      // Parse the staged memo without creating an Insert Text session or
      // committing a diagram label. The empty document has a blank view.
      const content = native && body.length ?
        await prepareResultText({ ...initialResultText, format: "Tina", body }) : undefined;
      setPreview(content);
      setMode("view");
    });
  }
  function insertResult()
  {
    const start = mode === "edit" ? editor.current?.selectionStart ?? source.length : source.length;
    const end = mode === "edit" ? editor.current?.selectionEnd ?? start : start;
    void runOperation("Reading current result…", async () =>
    {
      const expression = await onReadResult();
      if (expression == null) { setError("No current symbolic result. Run a symbolic analysis for this circuit and target."); return; }
      const prefix = source.slice(0, start);
      const insert = `${prefix && !prefix.endsWith("\n") && mode === "view" ? "\n" : ""}${formatResult(expression)}`;
      edit(prepareEquationSource(prefix + insert + source.slice(end)), start + insert.length);
    });
  }
  function selectAll()
  {
    const pane = editor.current;
    if (!pane || loading) { return; }
    if (mode === "edit") { pane.focus(); }
    pane.setSelectionRange(0, source.length, "forward");
    memo.select(selection(pane));
  }
  function copy(cut: boolean, drawing = false)
  {
    const pane = editor.current;
    if (!pane || loading || (cut && mode !== "edit")) { return; }
    if (pane.selectionStart === pane.selectionEnd)
    {
      if (cut || !source) { pane.focus(); return; }
      selectAll();
    }
    memo.select(selection(pane));
    const captured = memo.getSnapshot();
    void runOperation(cut ? "Cutting equation text…" : "Copying equation…", async () =>
    {
      const text = selectedMemoText(source, captured.range);
      const svg = drawing ? view.current?.querySelector("svg") : undefined;
      if (drawing && !svg) { throw new Error("Wait for the equation preview before copying."); }
      const frame = svg ? drawingFrame(svg) : undefined;
      if (frame && capabilities?.nativeClipboard && await nativeCopy(await frame, text, source, properties))
      {
        view.current?.focus();
        return;
      }
      if (frame && navigator.clipboard?.write && typeof ClipboardItem !== "undefined")
      {
        await navigator.clipboard.write([new ClipboardItem({
          "text/plain": new Blob([text], { type: "text/plain" }),
          "image/png": frame.then(equationImage),
        })]);
      }
      else
      {
        if (frame) { await frame; }
        if (!navigator.clipboard?.writeText) { throw new Error("Clipboard unavailable. Select text in Edit and use Ctrl+C."); }
        await navigator.clipboard.writeText(text);
      }
      if (cut)
      {
        memo.select(selection(pane));
        memo.replace(captured, "");
        setCaret(memo.getSnapshot().range);
      }
      else { (mode === "edit" ? pane : view.current)?.focus(); }
    });
  }
  function paste(provided?: string)
  {
    const pane = editor.current;
    if (!pane || loading || mode !== "edit") { return; }
    memo.select(selection(pane));
    const captured = memo.getSnapshot();
    void runOperation("Pasting equation text…", async () =>
    {
      if (provided === undefined && !navigator.clipboard?.readText)
      { throw new Error("Clipboard unavailable. Use Ctrl+V in Equation source."); }
      const text = provided ?? await navigator.clipboard.readText();
      if (!text) { return; }
      memo.select(selection(pane));
      memo.replace(captured, prepareMemoPaste(captured, text));
      setCaret(memo.getSnapshot().range);
    });
  }
  return <><section ref={ref} hidden={!visible} className="equation-window island" role="dialog" aria-modal="false" aria-labelledby={title}
    aria-busy={loading} style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      handleHelpKey(event, help);
      if (event.defaultPrevented) { return; }
      if (event.key === "Escape") { event.preventDefault(); if (!loading) { onClose(); } }
      if (event.key === "F5") { event.preventDefault(); }
      const history = textHistoryShortcut(event);
      if (history)
      {
        event.preventDefault();
        if (!loading && mode === "edit" && memo[history]())
        {
          setCaret(memo.getSnapshot().range);
          setError("");
        }
        return;
      }
      if (event.ctrlKey || event.metaKey)
      {
        const key = event.key.toLowerCase();
        if (!event.altKey && !event.shiftKey && ["a", "c", "x", "v"].includes(key))
        {
          // Leave native clipboard shortcuts on the textarea to the WebView.
          // They work even when its asynchronous clipboard API is unavailable.
          const pane = editor.current;
          if (!loading && event.target === pane && pane && key !== "a")
          {
            if (key === "c" && pane.selectionStart === pane.selectionEnd) { selectAll(); }
            return;
          }
          event.preventDefault();
          if (key === "a" && mode === "edit") { selectAll(); }
          if (key === "c" || key === "x") { copy(key === "x"); }
          if (key === "v") { paste(); }
          return;
        }
        if (["n", "o", "s"].includes(key))
        {
          event.preventDefault();
          if (!event.altKey && !event.shiftKey && key === "n") { requestReplacement("new"); }
          if (!event.altKey && !event.shiftKey && key === "o") { requestReplacement("open"); }
          if (!event.altKey && key === "s") { saveDocument(); }
        }
      }
    }}>
    <header className="equation-window-heading" tabIndex={0} aria-label="Move Equation Editor" onPointerDown={startMove}
      onPointerMove={(event) => { if (drag.current?.pointer === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); } }}
      onPointerUp={(event) => { if (drag.current?.pointer === event.pointerId) { drag.current = null; event.currentTarget.releasePointerCapture(event.pointerId); } }}
      onPointerCancel={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}
      onKeyDown={(event) =>
      {
        if (event.target !== event.currentTarget) { return; }
        const delta = ({ ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] } as Record<string, number[]>)[event.key];
        if (delta) { event.preventDefault(); move(position.x + delta[0], position.y + delta[1]); }
      }}>
      <h2 id={title}>Equation Editor</h2><button type="button" aria-label="Close Equation Editor" disabled={loading} onClick={onClose}>×</button>
    </header>
    <div className="equation-window-toolbar" role="toolbar" aria-label="Equation tools">
      <MenuBar label="Equation file menu" menus={[{ id: "EEFileMnu", label: "File", accelerator: 0, items: [
        { id: "EENewMnu", label: "New", disabled: loading, run: () => requestReplacement("new") },
        { id: "EEOpenMnu", label: "Open…", disabled: loading || !onOpenFile, run: () => requestReplacement("open") },
        { id: "EESaveMnu", label: "Save", disabled: loading || !onSaveFile, run: saveDocument },
        { id: "EESaveAsMnu", label: "Save As…", disabled: loading || !onSaveFile, run: saveDocument },
        { id: "EEExportMnu", label: "Export", disabled: loading || !native,
          children: [...pictureFormats.map(([format, id, label]) => ({ id, label, run: () =>
          {
            void runOperation("Exporting equation…", async () => { await exportDrawing(format, source, properties); });
          } })), ...(capabilities?.mathcad ? [{ id: "MathCadMnu", label: "MathCad…", run: () =>
          {
            void runOperation("Exporting worksheet…", async () => { await exportEquationMathcad(source); });
          } }] : [])] },
      ] }]} />
      <button type="button" disabled={loading} onClick={() => requestReplacement("new")}>New</button>
      <button type="button" disabled={loading || !onOpenFile} onClick={() => requestReplacement("open")}>Open…</button>
      <button type="button" disabled={loading || !onSaveFile} onClick={saveDocument}>Save</button>
      <button type="button" disabled={loading || !onSaveFile} onClick={saveDocument}>Save As…</button>
      <button type="button" disabled={loading} aria-pressed={mode === "edit"} onClick={() => setMode("edit")}>Edit</button>
      <button type="button" disabled={loading} aria-pressed={mode === "view"} onClick={() => showPreview(source)}>View</button>
      <button type="button" data-command-id="EESettingsMnu" disabled={loading} onClick={() => setSettings(true)}>Settings…</button>
      <span className="toolbar-spacer" />
      <button type="button" disabled={loading || !resultAvailable} onClick={insertResult}>Insert current result</button>
    </div>
    <div className="equation-window-toolbar equation-commands" role="toolbar" aria-label="Equation editing">
      {mode === "edit" ? <>
        <button type="button" data-command-id="EECutMnu" disabled={loading} onClick={() => copy(true)} title="Cut (Ctrl+X)">Cut</button>
        <button type="button" data-command-id="EECopyMnu" disabled={loading} onClick={() => copy(false)} title="Copy selection or all (Ctrl+C)">Copy</button>
        <button type="button" data-command-id="EEPasteMnu" disabled={loading} onClick={() => paste()} title="Paste (Ctrl+V)">Paste</button>
        <button type="button" disabled={loading} onClick={selectAll} title="Select all (Ctrl+A)">Select all</button>
      </> : <>
        <button type="button" data-command-id="EEInterpreterBtn" disabled={loading || !preview || !native}
          title="Generate editable Interpreter source from all equations"
          onClick={() => void runOperation("Generating program…", async () =>
          {
            onProgram(await translateEquation(source));
          })}>Interpreter</button>
        <button type="button" data-command-id="EECpyBtn" disabled={loading || !source} onClick={() => copy(false, true)}
        title="Copy the drawing and equation source where supported">Copy</button>
      </>}
      <span className="toolbar-spacer" />
      <label title="Append successful results instead of replacing earlier generated lines">
        <input type="checkbox" data-command-id="KeepresultsMnu" checked={keepResults} disabled={loading}
          onChange={event => setKeepResults(event.target.checked)} /> Keep results</label>
    </div>
    {mode === "edit" && <div className="equation-window-toolbar equation-templates" role="toolbar" aria-label="Equation templates">
      {templates.map(([name, command, action]) =>
        <button type="button" key={command} data-command-id={command} disabled={loading}
          title={"Insert " + name.toLowerCase() + " at the caret"} onClick={() => insertTemplate(action)}>{name}</button>)}
    </div>}
    <textarea ref={editor} hidden={mode !== "edit"} aria-label="Equation source" spellCheck={false} readOnly={loading}
      value={source}
      onSelect={(event) => { if (!loading && event.currentTarget.value === source) { memo.select(selection(event.currentTarget)); } }}
      onBeforeInput={(event) => { if (!loading) { memo.select(selection(event.currentTarget)); } }}
      onPaste={(event) => { event.preventDefault(); paste(event.clipboardData.getData("text/plain")); }}
      onChange={(event) => { memo.input(event.currentTarget.value, selection(event.currentTarget)); setError(""); }} />
    {mode === "view" && <div ref={view} className="equation-preview" role="region" aria-label="Equation preview" tabIndex={0}>
      {preview ? <StyledDrawing content={preview} properties={properties} label="Formatted equation" /> : source}
    </div>}
    {error && <p className="dialog-error" role="alert">{error}</p>}
    <footer><span role="status">{operation ?? (mode === "edit" ? "Edit mode" : "View mode")}</span>
      <span className="toolbar-spacer" />
      <button type="button" data-command-id="EEEquationEditorMnu" disabled={loading || !onHelp}
        title={onHelp ? "Open the TIARA wiki (F1)" : "Help is unavailable."} onClick={help}>Help</button>
      <button type="button" onClick={onFocusSheet}>Focus schematic</button>
      <button type="button" disabled={loading} onClick={onClose}>Close</button></footer>
  </section>
  {visible && settings && <EquationSettings initial={properties} onCancel={() => setSettings(false)}
    onAccept={value => { setProperties(value); setSettings(false); }} />}
  {visible && replacement && <Dialog title="Discard equation changes?" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="footer button[type=button]" submitLabel={replacement === "open" ? "Discard and open" : "Discard and create"}
    onCancel={() => setReplacement(null)} onSubmit={() => { setReplacement(null); replaceDocument(replacement); }}>
    <p>The current equation has unsaved changes.</p>
  </Dialog>}
  </>;
}
