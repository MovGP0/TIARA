import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent } from "react";
import { native, prepareResultText } from "../bridge";
import { initialResultText } from "../analysis-results/resultText";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout, EquationText } from "../formatted-text/types";
import { TextMemo } from "../insert-text/memo";
import { Dialog } from "../shared/Dialog";
import "./equation-editor.css";

const templates = [
  ["Fraction", "EEFractBtn", "insertFraction"], ["Exponent", "EEExponBtn", "insertExponent"],
  ["Index", "EEIndxBtn", "insertIndex"], ["Special character", "EESpecBtn", "insertSpecialCharacter"],
  ["Symbol", "EESymbolBtn", "insertSymbol"], ["Anchor", "EEAnchorBtn", "insertAnchor"],
] as const;

interface Props
{
  visible: boolean;
  activation: number;
  resultAvailable: boolean;
  result?: { expression: string };
  onOpenFile?: () => Promise<string | null>;
  onSaveFile?: (source: string) => Promise<boolean>;
  onReadResult: () => Promise<string | null>;
  onFocusSheet: () => void;
  onClose: () => void;
}

export function EquationEditorWindow({ visible, activation, resultAvailable, result, onOpenFile, onSaveFile, onReadResult, onFocusSheet, onClose }: Props)
{
  const title = useId();
  const ref = useRef<HTMLElement>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const view = useRef<HTMLDivElement>(null);
  const [preview, setPreview] = useState<EquationText>();
  const [layout, setLayout] = useState<EquationLayout>();
  const [source, setSource] = useState("");
  const [checkpoint, setCheckpoint] = useState("");
  const [caret, setCaret] = useState<{ offset: number } | null>(null);
  const [replacement, setReplacement] = useState<"new" | "open" | null>(null);
  const [mode, setMode] = useState<"edit" | "view">("edit");
  const [operation, setOperation] = useState<string | null>(null);
  const loading = operation !== null;
  const operationInProgress = useRef(false);
  const [error, setError] = useState("");
  const displayedResult = useRef<Props["result"]>(undefined);
  useEffect(() =>
  {
    if (!result || displayedResult.current === result || loading || replacement) { return; }
    displayedResult.current = result;
    const text = source + (source && !source.endsWith("\n") ? "\n" : "") + result.expression;
    setSource(text);
    setMode("edit");
    setError("");
    setCaret({ offset: text.length });
  }, [result, loading, replacement, source]);
  const [position, setPosition] = useState(() => ({ x: Math.max(12, window.innerWidth - 800), y: 80 }));
  const drag = useRef<{ pointer: number; x: number; y: number } | null>(null);
  useLayoutEffect(() =>
  {
    if (!caret) { return; }
    editor.current?.focus();
    editor.current?.setSelectionRange(caret.offset, caret.offset);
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
    setSource(text); setCheckpoint(text); setError(""); setMode("edit");
    setCaret({ offset: 0 });
  }
  async function runOperation(status: string, run: () => Promise<void>)
  {
    if (operationInProgress.current) { return; }
    operationInProgress.current = true; setOperation(status); setError("");
    try { await run(); }
    catch (reason) { setError(String(reason)); }
    finally { operationInProgress.current = false; setOperation(null); }
  }
  function replaceDocument(action: "new" | "open")
  {
    if (operationInProgress.current) { return; }
    if (action === "new") { setDocument(""); return; }
    if (!onOpenFile) { return; }
    void runOperation("Opening equation…", async () =>
    {
      const text = await onOpenFile();
      if (text !== null) { setDocument(text); }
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
  function insertTemplate(action: typeof templates[number][2])
  {
    const pane = editor.current;
    if (!pane || mode !== "edit" || operationInProgress.current) { return; }
    // The six template commands preserve selected text and insert at SelStart.
    const memo = new TextMemo(source, "Tina");
    try
    {
      memo.select({ start: pane.selectionStart, end: pane.selectionEnd, direction: pane.selectionDirection });
      memo[action]();
      const { body, range } = memo.getSnapshot();
      setError("");
      setSource(body);
      setCaret({ offset: range.start });
    }
    catch (reason) { setError(String(reason)); pane.focus(); }
  }
  function showPreview()
  {
    void runOperation("Formatting equation…", async () =>
    {
      // Parse the staged memo without creating an Insert Text session or
      // committing a diagram label. The empty document has a blank view.
      const content = native && source.length ?
        await prepareResultText({ ...initialResultText, format: "Tina", body: source }) : undefined;
      setPreview(content);
      setLayout(undefined);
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
      const insert = `${prefix && !prefix.endsWith("\n") && mode === "view" ? "\n" : ""}${expression}`;
      setSource(prefix + insert + source.slice(end)); setMode("edit");
      setCaret({ offset: start + insert.length });
    });
  }
  return <><section ref={ref} hidden={!visible} className="equation-window island" role="dialog" aria-modal="false" aria-labelledby={title}
    aria-busy={loading} style={{ left: position.x, top: position.y }} onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (event.key === "Escape") { event.preventDefault(); if (!loading) { onClose(); } }
      if (event.key === "F5") { event.preventDefault(); }
      if (event.ctrlKey || event.metaKey)
      {
        const key = event.key.toLowerCase();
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
      <button type="button" disabled={loading} onClick={() => requestReplacement("new")}>New</button>
      <button type="button" disabled={loading || !onOpenFile} onClick={() => requestReplacement("open")}>Open…</button>
      <button type="button" disabled={loading || !onSaveFile} onClick={saveDocument}>Save</button>
      <button type="button" disabled={loading || !onSaveFile} onClick={saveDocument}>Save As…</button>
      <button type="button" disabled={loading} aria-pressed={mode === "edit"} onClick={() => setMode("edit")}>Edit</button>
      <button type="button" disabled={loading} aria-pressed={mode === "view"} onClick={showPreview}>View</button>
      <span className="toolbar-spacer" />
      <button type="button" disabled={loading || !resultAvailable} onClick={insertResult}>Insert current result</button>
    </div>
    {mode === "edit" && <div className="equation-window-toolbar equation-templates" role="toolbar" aria-label="Equation templates">
      {templates.map(([name, command, action]) =>
        <button type="button" key={command} data-command-id={command} disabled={loading}
          title={"Insert " + name.toLowerCase() + " at the caret"} onClick={() => insertTemplate(action)}>{name}</button>)}
    </div>}
    <textarea ref={editor} hidden={mode !== "edit"} aria-label="Equation source" spellCheck={false} readOnly={loading}
      value={source} onChange={(event) => { setSource(event.target.value); setError(""); }} />
    {mode === "view" && <div ref={view} className="equation-preview" role="region" aria-label="Equation preview" tabIndex={0}>
      {preview ? <svg role="img" aria-label="Formatted equation" width={Math.ceil(layout?.width ?? 300) + 20}
        height={Math.ceil(layout?.height ?? 100) + 20}>
        <g transform="translate(10 10)"><EquationDrawing content={preview} onLayout={setLayout} /></g>
      </svg> : source}
    </div>}
    {error && <p className="dialog-error" role="alert">{error}</p>}
    <footer><span role="status">{operation ?? (mode === "edit" ? "Edit mode" : "View mode")}</span>
      <span className="toolbar-spacer" /><button type="button" onClick={onFocusSheet}>Focus schematic</button>
      <button type="button" disabled={loading} onClick={onClose}>Close</button></footer>
  </section>
  {visible && replacement && <Dialog title="Discard equation changes?" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="footer button[type=button]" submitLabel={replacement === "open" ? "Discard and open" : "Discard and create"}
    onCancel={() => setReplacement(null)} onSubmit={() => { setReplacement(null); replaceDocument(replacement); }}>
    <p>The current equation has unsaved changes.</p>
  </Dialog>}
  </>;
}
