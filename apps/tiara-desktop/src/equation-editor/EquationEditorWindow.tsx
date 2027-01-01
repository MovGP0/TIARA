import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { EquationSession, fit_equation_window } from "../wasm.ts";
import { equationCapabilities, exportEquationMathcad, native, prepareResultText, translateEquation, type EquationCapabilities } from "../bridge";
import { initialResultText } from "../analysis-results/resultText";
import type { EquationText } from "../formatted-text/types";
import { EquationSettings } from "../insert-text/EquationSettings";
import { prepareEquationSource } from "../insert-text/files";
import { formatResult } from "../insert-text/autoformat";
import { StyledDrawing } from "../insert-text/StyledDrawing";
import { selectedMemoText } from "../insert-text/copy";
import { prepareMemoPaste } from "../insert-text/paste";
import { TextMemo } from "../insert-text/memo";
import type { TextEntryRange } from "../insert-text/types";
import { Rsx } from "../instruments/Rsx";
import { MenuBar, type Menu, type MenuItem } from "../MenuBar";
import { type EquationFormat, exportDrawing, nativeCopy, pictureFormats } from "./artwork";
import { Dialog } from "../shared/Dialog";
import { handleHelpKey } from "../shared/modal";
import { svgClipboardImage } from "../svgClipboard";
import type { TextProperties } from "../types";
import "./equation-editor.css";

type Template = "insertFraction" | "insertExponent" | "insertIndex" | "insertSpecialCharacter" | "insertSymbol" | "insertAnchor";
type Operation = "help" | "open" | "save" | "format" | "readResult" | "cut" | "copy" | "paste" | "export" | "worksheet" | "translate";
type Mode = "edit" | "view";
type EditorEvent = { type: "edited" | "finished" | "resetReplacement" }
  | { type: "mode"; value: Mode } | { type: "settings"; value: boolean } | { type: "error"; value: string };
type EditorResponse = {
  mode: Mode; settings: boolean; operation: Operation | null; error: string; replacement: "new" | "open" | null;
};
type EquationCommand =
  | { type: "new" | "open" | "save" | "edit" | "view" | "settings" | "result" | "cut" | "copy" | "paste"
      | "worksheet" | "undo" | "redo" | "selectAll" | "interpreter" | "drawing" | "help" | "focusSheet" | "close" }
  | { type: "export"; value: EquationFormat }
  | { type: "keepResults"; value: boolean }
  | { type: "template"; value: Template };

type FileItem = Omit<MenuItem, "children"> & { command?: EquationCommand; children?: FileItem[] };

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
  const [session] = useState(() => new EquationSession(""));
  const [snapshot, publish] = useState(() => session.snapshot());
  const { mode, settings, operation, error, replacement }: EditorResponse = JSON.parse(snapshot);
  const loading = operation !== null;
  function update(event?: EditorEvent) {
    if (event) session.dispatch(JSON.stringify(event));
    publish(session.snapshot());
  }
  function setError(reason: unknown) { update({ type: "error", value: String(reason) }); }
  function setSettings(value: boolean) { update({ type: "settings", value }); }
  const [memo, setMemo] = useState(() => new TextMemo("", "Tina"));
  const { body: source } = useSyncExternalStore(memo.subscribe, memo.getSnapshot);
  const [caret, setCaret] = useState<TextEntryRange>();
  useEffect(() =>
  {
    if (!result || !session.accept_result(result)) return;
    try {
      const body = session.generated_result(source, formatResult(result.expression), prepareEquationSource);
      edit(body);
      showPreview(body);
    } catch (reason) { setError(reason); }
  }, [result, loading, replacement, source, settings, session]);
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
  useLayoutEffect(() =>
  {
    const frame = ref.current;
    if (!visible || !frame) return;
    const fit = () => fit_equation_window(frame);
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(frame);
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [visible]);
  function setDocument(text: string, previewMode = false)
  {
    const next = new TextMemo(text, "Tina");
    session.replace_document(text, previewMode);
    update();
    setMemo(next);
    setCaret(previewMode ? undefined : next.getSnapshot().range);
  }
  async function runOperation(status: Operation, run: () => Promise<void>)
  {
    if (!session.begin(JSON.stringify(status))) return;
    update();
    try { await run(); }
    catch (reason) { setError(reason); }
    finally { update({ type: "finished" }); }
  }
  function help()
  {
    if (!loading && onHelp) { void runOperation("help", onHelp); }
  }
  function replaceDocument(action: "new" | "open")
  {
    if (action === "new") { setDocument(""); return; }
    if (!onOpenFile) { return; }
    void runOperation("open", async () =>
    {
      const text = await onOpenFile();
      if (text === null) { return; }
      if (mode === "view")
      {
        const content = text ? await prepareResultText({ ...initialResultText, format: "Tina", body: text }) : undefined;
        setDocument(text, true);
        setPreview(content);
      }
      else { setDocument(text); }
    });
  }
  function requestReplacement(action: "new" | "open")
  {
    if (action === "open" && !onOpenFile) return;
    if (session.request(JSON.stringify(action), source)) replaceDocument(action);
    else update();
  }
  function saveDocument()
  {
    if (!onSaveFile) { return; }
    void runOperation("save", async () =>
    {
      if (await onSaveFile(source)) { session.saved(source); }
    });
  }
  function edit(text: string)
  {
    const offset = session.cursor();
    const cursor: TextEntryRange = { start: offset, end: offset, direction: "none" };
    memo.input(text, cursor);
    update({ type: "edited" });
    setCaret(cursor);
  }
  function insertTemplate(action: Template)
  {
    const pane = editor.current;
    if (!pane || mode !== "edit" || loading) { return; }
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
    void runOperation("format", async () =>
    {
      // Parse the staged memo without creating an Insert Text session or
      // committing a diagram label. The empty document has a blank view.
      const content = native && body.length ?
        await prepareResultText({ ...initialResultText, format: "Tina", body }) : undefined;
      setPreview(content);
      update({ type: "mode", value: "view" });
    });
  }
  function insertResult()
  {
    const start = editor.current?.selectionStart ?? source.length;
    const end = editor.current?.selectionEnd ?? start;
    void runOperation("readResult", async () =>
    {
      const expression = await onReadResult();
      if (expression == null) { setError("No current symbolic result. Run a symbolic analysis for this circuit and target."); return; }
      edit(session.insert_result(source, formatResult(expression), start, end, prepareEquationSource));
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
    void runOperation(cut ? "cut" : "copy", async () =>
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
    void runOperation("paste", async () =>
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
  // Slots can mount after the activation effect has already fired.
  const attachEditor = useCallback((pane: HTMLTextAreaElement | null) =>
  {
    editor.current = pane;
    if (pane && visible && mode === "edit")
    {
      pane.focus();
      const range = memo.getSnapshot().range;
      pane.setSelectionRange(range.start, range.end, range.direction);
    }
  }, [visible, mode, memo]);
  const attachPreview = useCallback((pane: HTMLDivElement | null) =>
  {
    view.current = pane;
    if (visible) { pane?.focus(); }
  }, [visible]);

  function send(command: EquationCommand)
  {
    switch (command.type)
    {
      case "new": case "open": requestReplacement(command.type); break;
      case "save": saveDocument(); break;
      case "export": void runOperation("export", async () => { await exportDrawing(command.value, source, properties); }); break;
      case "worksheet": void runOperation("worksheet", async () => { await exportEquationMathcad(source); }); break;
      case "edit": update({ type: "mode", value: "edit" }); break;
      case "undo": case "redo":
        if (memo[command.type]()) {
          setCaret(memo.getSnapshot().range);
          setError("");
        }
        break;
      case "view": showPreview(source); break;
      case "settings": setSettings(true); break;
      case "result": insertResult(); break;
      case "cut": copy(true); break;
      case "copy": copy(false); break;
      case "paste": paste(); break;
      case "selectAll": selectAll(); break;
      case "drawing": copy(false, true); break;
      case "interpreter": void runOperation("translate", async () => { onProgram(await translateEquation(source)); }); break;
      case "keepResults": session.keep_results(command.value); break;
      case "template": insertTemplate(command.value); break;
      case "help": help(); break;
      case "focusSheet": onFocusSheet(); break;
      case "close": onClose(); break;
    }
  }
  const available = [
    onOpenFile && "open", onSaveFile && "save", onHelp && "help", resultAvailable && "result",
    native && preview && "interpreter", source && "drawing",
  ].filter(Boolean);
  const file: Omit<Menu, "items"> & { items: FileItem[] } = JSON.parse(session.file_menu(JSON.stringify({
    formats: pictureFormats,
    services: [onOpenFile && "open", onSaveFile && "save", native && "export", capabilities?.mathcad && "mathcad"].filter(Boolean),
  })));
  function connect({ command, children, ...item }: FileItem): MenuItem {
    return { ...item, children: children?.map(connect), run: command && (() => send(command)) };
  }
  const menu = <MenuBar label="Equation file menu" menus={[{ ...file, items: file.items.map(connect) }]} />;
  const documentPane = <>
    <textarea ref={attachEditor} hidden={mode !== "edit"} aria-label="Equation source" spellCheck={false} readOnly={loading}
      value={source}
      onSelect={(event) => { if (!loading && event.currentTarget.value === source) { memo.select(selection(event.currentTarget)); } }}
      onBeforeInput={(event) => { if (!loading) { memo.select(selection(event.currentTarget)); } }}
      onPaste={(event) => { event.preventDefault(); paste(event.clipboardData.getData("text/plain")); }}
      onChange={(event) => { memo.input(event.currentTarget.value, selection(event.currentTarget)); setError(""); }} />
    {mode === "view" && <div ref={attachPreview} className="equation-preview" role="region" aria-label="Equation preview" tabIndex={0}>
      {preview ? <StyledDrawing content={preview} properties={properties} label="Formatted equation" /> : source}
    </div>}
  </>;
  return <><section ref={ref} hidden={!visible} className="equation-window island" role="dialog" aria-modal="false" aria-labelledby={title}
    aria-busy={loading} onKeyDown={(event) =>
    {
      event.stopPropagation();
      handleHelpKey(event, help);
      if (event.defaultPrevented) { return; }
      const pane = editor.current;
      const command = session.shortcut(event.nativeEvent, event.target === pane, pane?.selectionStart === pane?.selectionEnd);
      if (command) send(JSON.parse(command));
    }}>
    <Rsx view="EquationEditorWindow" snapshot={{ title, mode, operation, error, available }}
      send={send} slots={{ menu, document: documentPane }} />
  </section>
  {visible && settings && <EquationSettings initial={properties} onCancel={() => setSettings(false)}
    onAccept={value => { setProperties(value); setSettings(false); }} />}
  {visible && replacement && <Dialog title="Discard equation changes?" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="footer button[type=button]" submitLabel={replacement === "open" ? "Discard and open" : "Discard and create"}
    onCancel={() => update({ type: "resetReplacement" })} onSubmit={() => { update({ type: "resetReplacement" }); replaceDocument(replacement); }}>
    <p>The current equation has unsaved changes.</p>
  </Dialog>}
  </>;
}
