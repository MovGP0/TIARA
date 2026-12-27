import { useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { Dialog } from "../shared/Dialog";
import { MenuBar } from "../MenuBar";
import { EDIT_TOOLS } from "./domain";
import { TextEntryActions } from "./actions";
import { isTextCopy, isTextCut, isTextPaste, isTextSelectAll, textHistoryShortcut, textToolsMenu } from "./menu";
import { TextMemo } from "./memo";
import { EquationSettings, TextFontDialog } from "./EquationSettings";
import { rememberFrame, startAppearance } from "./frame";
import { BackgroundDialog } from "./BackgroundDialog";
import { StyledDrawing } from "./StyledDrawing";
import { memoWrapStyle, wrapMemoForAcceptance } from "./wrap";
import type { TextAppearance, TextProperties } from "../types";
import type { EquationText, TextFormat } from "../formatted-text/types";
import type { TextEntryRange, TextInsertionAction, TextInsertionInfo } from "./types";
import "./insert-text.css";

const TEMPLATE_TOOLS =
{
  Symbol:
  {
    command: "SymbolBtn",
    action: "insertSymbol",
  },
  Fraction:
  {
    command: "FracBtn",
    action: "insertFraction",
  },
  Exponent:
  {
    command: "ExpBtn",
    action: "insertExponent",
  },
  "Special character":
  {
    command: "SpecBtn",
    action: "insertSpecialCharacter",
  },
  Index:
  {
    command: "IndxBtn",
    action: "insertIndex",
  },
  Anchor:
  {
    command: "AnchorBtn",
    action: "insertAnchor",
  },
} as const;
type TemplateTool = keyof typeof TEMPLATE_TOOLS;

function isTemplateTool(tool: string): tool is TemplateTool
{
  return Object.hasOwn(TEMPLATE_TOOLS, tool);
}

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

export function TextDialog({ initial, onAction, onHelp, onCopy, onPaste, onOpen, onSelectSaveAs, onWriteEquation, onPreview, onClose }: Props)
{
  const [draft] = useState(() => new TextMemo(initial.existing?.body, initial.existing?.textFormat));
  const { body, mode, textFormat } = useSyncExternalStore(draft.subscribe, draft.getSnapshot);
  const [preview, setPreview] = useState<{ body: string; format: TextFormat; content: EquationText }>();
  const [defaults] = useState(() => startAppearance(initial));
  const [appearance, setAppearance] = useState<TextAppearance>(defaults.appearance);
  const frame = useRef({ appearance, color: defaults.color });
  frame.current.appearance = appearance;
  const [wrapLines, setWrapLines] = useState(false);
  const [panel, setPanel] = useState<"settings" | "font" | "color">();
  const previewPanel = useRef<HTMLDivElement>(null);
  const showPreview = mode === "View" && preview?.body === body && preview.format === textFormat;
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [selectionCompletion, setSelectionCompletion] = useState(0);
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
  const pendingRange = useRef<TextEntryRange | null>(null);
  useLayoutEffect(() =>
  {
    if (pendingRange.current && textarea.current)
    {
      const range = pendingRange.current;
      if (draft.getSnapshot().mode === "View" && previewPanel.current)
      {
        previewPanel.current.focus();
      }
      else
      {
        textarea.current.focus();
      }
      textarea.current.setSelectionRange(range.start, range.end, range.direction);
      draft.select(range);
      pendingRange.current = null;
    }
  }, [selectionCompletion, draft]);
  function captureSelection(memo: HTMLTextAreaElement)
  {
    if (memo.value === draft.getSnapshot().body)
    {
      draft.select({ start: memo.selectionStart, end: memo.selectionEnd, direction: memo.selectionDirection });
    }
  }
  function history(command: "undo" | "redo")
  {
    if (actions.available && draft[command]())
    {
      pendingRange.current = draft.getSnapshot().range;
      setSelectionCompletion((value) => value + 1);
      setError("");
    }
  }
  function insert(tool: TemplateTool)
  {
    if (!actions.available)
    {
      return;
    }
    if (textarea.current)
    {
      captureSelection(textarea.current);
    }
    actions[TEMPLATE_TOOLS[tool].action](draft);
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  async function view()
  {
    if (!actions.available)
    {
      return;
    }
    if (textarea.current)
    {
      captureSelection(textarea.current);
    }
    await actions.view(draft, (session, source, format) => ports.current.onPreview(session, source, format), (content) =>
    {
      const captured = draft.getSnapshot();
      setPreview({ body: captured.body, format: captured.textFormat, content });
    });
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  async function openFile()
  {
    if (!actions.canOpen)
    {
      return;
    }
    if (textarea.current)
    {
      captureSelection(textarea.current);
    }
    await actions.openFile(draft, (session) => ports.current.onOpen(session),
      (session, source, format) => ports.current.onPreview(session, source, format), (content) =>
      {
        const current = draft.getSnapshot();
        setPreview({ body: current.body, format: current.textFormat, content });
      });
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  async function saveFile(command: "save" | "saveAs")
  {
    if (!actions.canSaveFile)
    {
      return;
    }
    if (textarea.current)
    {
      captureSelection(textarea.current);
    }
    await actions[command](draft, (session, source) => ports.current.onSelectSaveAs(session, source),
      (session, handle) => ports.current.onWriteEquation(session, handle));
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  function selectAll()
  {
    actions.selectAll(textarea.current?.value ?? body, (range) =>
    {
      pendingRange.current = range;
      draft.select(range);
      setSelectionCompletion((value) => value + 1);
    });
  }
  async function copy()
  {
    const memo = textarea.current;
    if (!memo || !actions.canCopy)
    {
      return;
    }
    const range = { start: memo.selectionStart, end: memo.selectionEnd, direction: memo.selectionDirection };
    pendingRange.current = range;
    await actions.copy(memo.value, range, (session, text) => ports.current.onCopy(session, text));
    setSelectionCompletion((value) => value + 1);
  }
  async function cut()
  {
    const memo = textarea.current;
    if (!memo || !actions.canCopy || draft.getSnapshot().mode !== "Edit")
    {
      return;
    }
    captureSelection(memo);
    await actions.cut(draft, (session, text) => ports.current.onCopy(session, text));
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  async function help()
  {
    if (actions.busy || initial.helpAvailable !== true)
    {
      return;
    }
    if (textarea.current)
    {
      pendingRange.current = { start: textarea.current.selectionStart, end: textarea.current.selectionEnd, direction: textarea.current.selectionDirection };
    }
    await actions.help();
    setSelectionCompletion((value) => value + 1);
  }
  async function paste()
  {
    const memo = textarea.current;
    if (!memo || !actions.canPaste || draft.getSnapshot().mode !== "Edit")
    {
      return;
    }
    captureSelection(memo);
    await actions.paste(draft, (session) => ports.current.onPaste(session));
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion((value) => value + 1);
  }
  async function copyAll()
  {
    const memo = textarea.current;
    if (!memo || !actions.canCopy)
    {
      return;
    }
    await actions.copyAll(memo.value, (range) =>
    {
      memo.setSelectionRange(range.start, range.end, range.direction);
      draft.select(range);
      pendingRange.current = range;
    }, (session, text) => ports.current.onCopy(session, text));
    setSelectionCompletion((value) => value + 1);
  }
  function restoreSelection()
  {
    pendingRange.current = draft.getSnapshot().range;
    setSelectionCompletion(value => value + 1);
  }
  function finishSettings(properties?: TextProperties)
  {
    if (properties) { setAppearance({ ...appearance, properties }); }
    setPanel(undefined);
    restoreSelection();
  }
  function submit()
  {
    if (!actions.available || panel) { return; }
    const current = draft.getSnapshot();
    try
    {
      const text = wrapLines && textarea.current ? wrapMemoForAcceptance(current.body, textarea.current) : current.body;
      if (initial.appearance && appearance !== initial.appearance)
      {
        void actions.send({ type: "acceptStyled", body: text, format: current.textFormat, appearance });
      }
      else
      {
        void actions.send({ type: current.textFormat === "Tina" ? "acceptEquation" : "accept", body: text });
      }
    }
    catch (reason) { setError(String(reason)); }
  }
  const settings = { initial: appearance.properties, onAccept: finishSettings, onCancel: () => finishSettings() };
  return <><Dialog title="Text" className="insert-text-dialog" busy={busy} error={error} initialFocus="textarea"
    onKeyDown={(event) =>
    {
      if (isTextSelectAll(event))
      {
        event.preventDefault();
        selectAll();
      }
      else if (isTextCopy(event))
      {
        event.preventDefault();
        void copy();
      }
      else if (isTextCut(event))
      {
        event.preventDefault();
        void cut();
      }
      else if (isTextPaste(event))
      {
        event.preventDefault();
        void paste();
      }
      else
      {
        const command = textHistoryShortcut(event);
        if (command)
        {
          event.preventDefault();
          history(command);
        }
      }
    }}
    helpAvailable={initial.helpAvailable === true} onHelp={help}
    helpUnavailableReason="No installed Windows help file was found."
    onSubmit={submit}
    onCancel={() => void actions.send({ type: "cancel" })}
    actions={<><fieldset className="text-entry-popup" disabled={busy} aria-label="Text popup commands">
      <MenuBar label="Text tools menu" menus={[textToolsMenu({ available: () => actions.available && !panel, selectAll,
        settings: {
          AutoWrapMnu: { checked: wrapLines, run: () =>
          {
            if (textarea.current) { captureSelection(textarea.current); }
            setWrapLines(value => !value);
            restoreSelection();
          } },
          ...(initial.appearance && {
            NoneMnu: { checked: appearance.border === "none", run: () => setAppearance({ ...appearance, border: "none" }) },
            SolidMnu: { checked: appearance.border === "solid", run: () => setAppearance({ ...appearance, border: "solid" }) },
            DottedMnu: { checked: appearance.border === "dotted", run: () => setAppearance({ ...appearance, border: "dotted" }) },
            OpaqueMnu: { checked: appearance.background !== null, run: () =>
            {
              setAppearance({ ...appearance, background: frame.current.color });
              setPanel("color");
            } },
            TransparentMnu: { checked: appearance.background === null, run: () => setAppearance({ ...appearance, background: null }) },
            PopupText: { checked: appearance.popup,
              reason: initial.popupAvailable === false ? "This legacy TSC text record has no popup mode field." : undefined,
              run: () => setAppearance({ ...appearance, popup: !appearance.popup }) },
            Properties1: { run: () => setPanel("settings") },
          }),
        },
        open: { available: () => actions.canOpen, run: () => void openFile() },
        save: { available: () => actions.canSaveFile, run: () => void saveFile("save") },
        saveAs: { available: () => actions.canSaveFile, run: () => void saveFile("saveAs") },
        copy: { available: () => actions.canCopy, run: () => void copy() },
        cut: { available: () => actions.canCopy && draft.getSnapshot().mode === "Edit", run: () => void cut() },
        paste: { available: () => actions.canPaste && draft.getSnapshot().mode === "Edit", run: () => void paste() } })]} />
      </fieldset><button type="button" disabled={!initial.appearance || busy} onClick={() => setPanel("font")}>Font</button>
      <button type="button" disabled={!initial.appearance || busy} onClick={() => setPanel("settings")} aria-label="Text properties">…</button></>}>
    <div className="text-entry-tools" role="group" aria-label="Text tools">
      {(["View", "Edit"] as const).map((value) => <button key={value} type="button" aria-pressed={mode === value} onClick={() =>
      {
        if (actions.available)
        {
          if (value === "View")
          {
            void view();
          }
          else
          {
            draft.changeMode(value);
            pendingRange.current = draft.getSnapshot().range;
            setSelectionCompletion((completion) => completion + 1);
          }
        }
      }}>{value}</button>)}
      {mode === "Edit" ? EDIT_TOOLS.map((tool) => <button key={tool} type="button" disabled={!isTemplateTool(tool) || !actions.available}
        data-command-id={isTemplateTool(tool) ? TEMPLATE_TOOLS[tool].command : undefined}
        onClick={isTemplateTool(tool) ? () => insert(tool) : undefined}
        title={isTemplateTool(tool) ? `Insert ${tool.toLowerCase()} template at the caret` : `${tool} is not supported yet.`}>{tool}</button>)
        : <button type="button" data-command-id="TDCopyBtn" disabled={!actions.canCopy}
          title={actions.canCopy ? "Copy the complete memo source" : "Copy requires the system clipboard service and an idle text entry."}
          onClick={() => void copyAll()}>Copy to Clipboard</button>}
    </div>
    <label className="text-entry-body" style={showPreview ? { display: "none" } : undefined}>Text<textarea ref={textarea} aria-label="Text body" value={body} readOnly={mode === "View"} {...memoWrapStyle(wrapLines)}
      onCopy={(event) => { event.preventDefault(); void copy(); }}
      onCut={(event) => { event.preventDefault(); void cut(); }}
      onPaste={(event) => { event.preventDefault(); void paste(); }}
      onSelect={(event) => { if (actions.available) { captureSelection(event.currentTarget); } }}
      onBeforeInput={(event) =>
      {
        const command = (event.nativeEvent as InputEvent).inputType;
        if (command === "historyUndo" || command === "historyRedo")
        {
          event.preventDefault();
          history(command === "historyUndo" ? "undo" : "redo");
        }
        else if (!actions.available || mode !== "Edit")
        {
          event.preventDefault();
        }
        else
        {
          captureSelection(event.currentTarget);
        }
      }}
      onChange={(event) =>
      {
        const memo = event.currentTarget;
        if (actions.available && draft.getSnapshot().mode === "Edit")
        {
          draft.input(memo.value, { start: memo.selectionStart, end: memo.selectionEnd, direction: memo.selectionDirection });
          setError("");
        }
        else
        {
          memo.value = draft.getSnapshot().body;
        }
      }} /></label>
    {showPreview && <div ref={previewPanel} className="text-entry-preview" tabIndex={0} role="region" aria-label="Text preview">
      <StyledDrawing label="Text drawing" content={preview.content} properties={appearance.properties} frame={appearance} />
    </div>}
    <p className="dialog-hint">Insert text at {initial.at.x}, {initial.at.y}. The text tools insert editable templates. View shows the drawing. {wrapLines && " Wrap lines adds line breaks when you click OK."}{appearance.popup && " Hover over the note on the sheet to read its full text."}</p>
  </Dialog>
    {panel === "settings" && <EquationSettings {...settings} />}
    {panel === "font" && <TextFontDialog {...settings} />}
    {panel === "color" && <BackgroundDialog initial={frame.current.color} onCancel={() => finishSettings()} onAccept={color =>
    {
      frame.current.color = color;
      setAppearance({ ...appearance, background: color });
      finishSettings();
    }} />}
  </>;
}
