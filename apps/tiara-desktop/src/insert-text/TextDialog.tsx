import { useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { Dialog } from "../shared/Dialog";
import { MenuBar } from "../MenuBar";
import { Rsx } from "../instruments/Rsx";
import { TextEntryActions } from "./actions";
import { textToolsMenu } from "./menu";
import { memo_shortcut, MemoShortcut } from "../wasm.ts";
import { TextMemo } from "./memo";
import { EquationSettings, TextFontDialog } from "./EquationSettings";
import { rememberFrame, startAppearance } from "./frame";
import { BackgroundDialog } from "./BackgroundDialog";
import { StyledDrawing } from "./StyledDrawing";
import { wrapMemoForAcceptance } from "./wrap";
import type { TextAppearance, TextProperties } from "../types";
import type { EquationText, TextFormat } from "../formatted-text/types";
import type { TextEntryRange, TextInsertionAction, TextInsertionInfo } from "./types";
import "./insert-text.css";

type Template = "insertFraction" | "insertExponent" | "insertSpecialCharacter" | "insertIndex" | "insertSymbol" | "insertAnchor";
type EditorEvent = "MountedEvent" | "SelectionEvent" | "InputEvent" | "CopyCommand" | "CutCommand" | "PasteCommand";
type Frame = { appearance: TextAppearance; color: number; wrap: boolean };
type Action = "WrapCommand" | "OpaqueCommand" | "TransparentCommand" | "PopupCommand" | "SettingsCommand" | "FontCommand"
  | { BorderCommand: TextAppearance["border"] } | { SettingsResponse: TextProperties | null }
  | { ColorResponse: number } | { SubmitQuery: { body: string; format: TextFormat } };
type Message = "ViewCommand" | "EditCommand" | "CopyAllCommand" | "SettingsCommand" | "FontCommand"
  | { InsertCommand: Template } | { SubmitCommand: TextInsertionAction }
  | { FrameEvent: { frame: Frame; panel: "settings" | "font" | "color" | null; restore: boolean } };

interface Props
{
  initial: TextInsertionInfo;
  onAction: (session: string, action: TextInsertionAction) => Promise<void>;
  onHelp: (session: string) => Promise<void>;
  onCopy: (session: string, text: string) => Promise<void>;
  onPaste: (session: string) => Promise<string | null>;
  onOpen: (session: string) => Promise<string | null>;
  onSelectSaveAs: (session: string, body: string) => Promise<string | null>;
  onWriteEquation: (session: string, handle: string) => Promise<void>;
  onPreview: (session: string, body: string, format: TextFormat) => Promise<EquationText>;
  onClose: (accepted: boolean) => void;
}

export function TextDialog(props: Props)
{
  return <Entry key={props.initial.session} {...props} />;
}

function Entry({ initial, onAction, onHelp, onCopy, onPaste, onOpen, onSelectSaveAs, onWriteEquation, onPreview, onClose }: Props)
{
  const [draft] = useState(() => new TextMemo(initial.existing?.body, initial.existing?.textFormat));
  const { body, mode, textFormat } = useSyncExternalStore(draft.subscribe, draft.getSnapshot);
  const [preview, setPreview] = useState<{ body: string; format: TextFormat; content: EquationText }>();
  const [defaults] = useState(() => startAppearance(initial));
  const [state, setState] = useState<Frame>({ ...defaults, wrap: false });
  const { appearance, wrap: wrapLines } = state;
  const frame = useRef(state);
  const [panel, setPanel] = useState<"settings" | "font" | "color" | null>(null);
  const [request, setRequest] = useState<{ sequence: number; action: Action }>();
  function ask(action: Action) {
    setRequest(previous => ({ sequence: (previous?.sequence ?? 0) + 1, action }));
  }
  const editor = useRef<HTMLDivElement>(null);
  const showPreview = mode === "View" && preview?.body === body && preview.format === textFormat;
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [restore, setRestore] = useState<{ sequence: number; range: TextEntryRange }>();
  const ports = useRef({ onAction, onHelp, onCopy, onPaste, onOpen, onSelectSaveAs, onWriteEquation, onPreview, onClose });
  ports.current = { onAction, onHelp, onCopy, onPaste, onOpen, onSelectSaveAs, onWriteEquation, onPreview, onClose };
  const [actions] = useState(() => new TextEntryActions(initial,
    (session, action) => ports.current.onAction(session, action),
    (session) => ports.current.onHelp(session),
    { busy: setBusy, error: setError, close: (accepted) => {
      if (initial.appearance) { rememberFrame(frame.current.appearance, frame.current.color); }
      ports.current.onClose(accepted);
    } }));
  const textarea = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const memo = textarea.current;
    if (memo && memo.value !== body) memo.value = body;
  }, [body]);

  function selection(memo: HTMLTextAreaElement): TextEntryRange {
    return { start: memo.selectionStart, end: memo.selectionEnd, direction: memo.selectionDirection };
  }
  function capture() {
    const memo = textarea.current;
    if (memo && memo.value === draft.getSnapshot().body) draft.select(selection(memo));
  }
  function restoreSelection(range = draft.getSnapshot().range) {
    draft.select(range);
    setRestore(previous => ({ sequence: (previous?.sequence ?? 0) + 1, range }));
  }
  function editorEvent(event: EditorEvent) {
    if (event === "MountedEvent") {
      const area = editor.current?.querySelector("textarea");
      if (!area) return;
      textarea.current = area;
      area.value = draft.getSnapshot().body;
      // Use the native event so browser history commands and IME updates are
      // distinguished before the browser changes the captured selection.
      area.onbeforeinput = input => {
        if (input.inputType === "historyUndo" || input.inputType === "historyRedo") {
          input.preventDefault();
          history(input.inputType === "historyUndo" ? "undo" : "redo");
        } else if (!actions.available || draft.getSnapshot().mode !== "Edit") {
          input.preventDefault();
        } else capture();
      };
      return;
    }
    const memo = textarea.current;
    if (!memo) return;
    switch (event) {
      case "CopyCommand": void copy(); break;
      case "CutCommand": void cut(); break;
      case "PasteCommand": void paste(); break;
      case "SelectionEvent": if (actions.available) capture(); break;
      case "InputEvent":
        if (actions.available && draft.getSnapshot().mode === "Edit") {
          draft.input(memo.value, selection(memo));
          setError("");
        } else memo.value = draft.getSnapshot().body;
    }
  }
  function history(command: "undo" | "redo")
  {
    if (actions.available && draft[command]()) { restoreSelection(); setError(""); }
  }
  function insert(tool: Template)
  {
    if (!actions.available) { return; }
    capture();
    actions[tool](draft);
    restoreSelection();
  }
  function show(content: EquationText)
  {
    const current = draft.getSnapshot();
    setPreview({ body: current.body, format: current.textFormat, content });
  }
  async function view()
  {
    if (!actions.available) { return; }
    capture();
    await actions.view(draft, ports.current.onPreview, show);
    restoreSelection();
  }
  async function openFile()
  {
    if (!actions.canOpen) { return; }
    capture();
    await actions.openFile(draft, ports.current.onOpen,
      (session, source, format) => ports.current.onPreview(session, source, format), show);
    restoreSelection();
  }
  async function saveFile(command: "save" | "saveAs")
  {
    if (!actions.canSaveFile) { return; }
    capture();
    await actions[command](draft, ports.current.onSelectSaveAs,
      (session, handle) => ports.current.onWriteEquation(session, handle));
    restoreSelection();
  }
  function selectAll() {
    actions.selectAll(textarea.current?.value ?? body, restoreSelection);
  }
  async function copy() {
    const memo = textarea.current;
    if (!memo || !actions.canCopy) return;
    const range = selection(memo);
    await actions.copy(memo.value, range, ports.current.onCopy);
    restoreSelection(range);
  }
  async function cut() {
    if (!textarea.current || !actions.canCopy || draft.getSnapshot().mode !== "Edit") return;
    capture();
    await actions.cut(draft, ports.current.onCopy);
    restoreSelection();
  }
  async function help() {
    if (actions.busy || initial.helpAvailable !== true) return;
    const range = textarea.current && selection(textarea.current);
    await actions.help();
    if (range) restoreSelection(range);
  }
  async function paste() {
    if (!textarea.current || !actions.canPaste || draft.getSnapshot().mode !== "Edit") return;
    capture();
    await actions.paste(draft, ports.current.onPaste);
    restoreSelection();
  }
  async function copyAll() {
    const memo = textarea.current;
    if (!memo || !actions.canCopy) return;
    await actions.copyAll(memo.value, range => {
      memo.setSelectionRange(range.start, range.end, range.direction);
      draft.select(range);
    }, ports.current.onCopy);
    restoreSelection();
  }
  function dispatch(message: Message)
  {
    if (message === "ViewCommand") { void view(); }
    else if (message === "EditCommand") {
      if (actions.available) { draft.changeMode("Edit"); restoreSelection(); }
    }
    else if (message === "CopyAllCommand") { void copyAll(); }
    else if (message === "SettingsCommand" || message === "FontCommand") { ask(message); }
    else if ("InsertCommand" in message) { insert(message.InsertCommand); }
    else if ("SubmitCommand" in message) { void actions.send(message.SubmitCommand); }
    else {
      const update = message.FrameEvent;
      frame.current = update.frame;
      setState(update.frame);
      setPanel(update.panel);
      if (update.restore) { restoreSelection(); }
    }
  }
  function finishSettings(properties?: TextProperties) { ask({ SettingsResponse: properties ?? null }); }
  function submit()
  {
    if (!actions.available || panel) { return; }
    const current = draft.getSnapshot();
    try
    {
      const text = wrapLines && textarea.current ? wrapMemoForAcceptance(current.body, textarea.current) : current.body;
      ask({ SubmitQuery: { body: text, format: current.textFormat } });
    }
    catch (reason) { setError(String(reason)); }
  }
  const settings = { initial: appearance.properties, onAccept: finishSettings, onCancel: () => finishSettings() };
  return <><Dialog title="Text" className="insert-text-dialog" busy={busy} error={error} initialFocus="textarea"
    onKeyDown={event => {
      const command = memo_shortcut(event.key, event.ctrlKey || event.metaKey, event.altKey, event.shiftKey);
      if (command === undefined) return;
      event.preventDefault();
      switch (command) {
        case MemoShortcut.SelectAll: selectAll(); break;
        case MemoShortcut.Copy: void copy(); break;
        case MemoShortcut.Cut: void cut(); break;
        case MemoShortcut.Paste: void paste(); break;
        case MemoShortcut.Undo: history("undo"); break;
        case MemoShortcut.Redo: history("redo"); break;
      }
    }}
    helpAvailable={initial.helpAvailable === true} onHelp={help}
    onSubmit={submit}
    onCancel={() => void actions.send({ type: "cancel" })}
    actions={<Rsx<Message> view="TextDialogActions" snapshot={{ busy, editable: !!initial.appearance }}
      send={dispatch} slots={{ menu:
      <MenuBar label="Text tools menu" menus={[textToolsMenu({ available: () => actions.available && !panel, selectAll,
        settings: {
          AutoWrapMnu: { checked: wrapLines, run: () =>
          {
            capture();
            ask("WrapCommand");
          } },
          ...(initial.appearance && {
            NoneMnu: { checked: appearance.border === "none", run: () => ask({ BorderCommand: "none" }) },
            SolidMnu: { checked: appearance.border === "solid", run: () => ask({ BorderCommand: "solid" }) },
            DottedMnu: { checked: appearance.border === "dotted", run: () => ask({ BorderCommand: "dotted" }) },
            OpaqueMnu: { checked: appearance.background !== null, run: () => ask("OpaqueCommand") },
            TransparentMnu: { checked: appearance.background === null, run: () => ask("TransparentCommand") },
            PopupText: { checked: appearance.popup,
              reason: initial.popupAvailable === false ? "This legacy TSC text record has no popup mode field." : undefined,
              run: () => ask("PopupCommand") },
            Properties1: { run: () => ask("SettingsCommand") },
          }),
        },
        open: { available: () => actions.canOpen, run: () => void openFile() },
        save: { available: () => actions.canSaveFile, run: () => void saveFile("save") },
        saveAs: { available: () => actions.canSaveFile, run: () => void saveFile("saveAs") },
        copy: { available: () => actions.canCopy, run: () => void copy() },
        cut: { available: () => actions.canCopy && draft.getSnapshot().mode === "Edit", run: () => void cut() },
        paste: { available: () => actions.canPaste && draft.getSnapshot().mode === "Edit", run: () => void paste() } })]} />
      }} />}>
    <Rsx<Message> view="TextDialog" send={dispatch} snapshot={{
      initial: { ...defaults, styled: !!initial.appearance && defaults.appearance !== initial.appearance },
      at: initial.at, mode, available: actions.available, canCopy: actions.canCopy, request,
    }} slots={{ memo: <div ref={editor}>
      <Rsx<EditorEvent> view="TextMemoEditor" send={editorEvent}
        snapshot={{ restore, wrap: wrapLines, readonly: mode === "View", preview: showPreview }}
        slots={{ drawing: showPreview && <StyledDrawing label="Text drawing"
          content={preview.content} properties={appearance.properties} frame={appearance} /> }} />
    </div> }} />
  </Dialog>
    {panel === "settings" && <EquationSettings {...settings} />}
    {panel === "font" && <TextFontDialog {...settings} />}
    {panel === "color" && <BackgroundDialog initial={state.color} onCancel={() => finishSettings()}
      onAccept={color => ask({ ColorResponse: color })} />}
  </>;
}
