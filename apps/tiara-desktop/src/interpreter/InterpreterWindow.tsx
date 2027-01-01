import { useEffect, useLayoutEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { MenuBar, type MenuItem } from "../MenuBar";
import { Dialog } from "../shared/Dialog";
import type { AnalysisStatus } from "../analysis";
import type { Snapshot } from "../types";
import { DrawingPreferencesDialog } from "../drawing-preferences/DrawingPreferencesDialog";
import type { DrawingPreferencesInfo } from "../drawing-preferences/types";
import { Rsx } from "../instruments/Rsx";
import { fit_interpreter, InterpreterSession } from "../wasm.ts";
import type { TextEntryRange } from "../insert-text/types";
import { InterpreterSearch, matches } from "./InterpreterSearch";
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

type Action = "New" | "Open" | "Save" | "SaveAs" | "Close" | "Undo" | "Redo" | "Cut" | "Copy" | "Paste"
  | "Delete" | "SelectAll" | "Symbols" | "Find" | "Again" | "Replace" | "Run" | "RunMenu" | "Evaluate"
  | "Stop" | "Numerical" | "Drawing" | "Help" | "Refresh";
type MenuResponse = { id: string; label: string; items: (MenuItem & { action: Action })[] };
type EditorInput =
  | { type: "InputEvent"; source: string; range: TextEntryRange }
  | { type: "SelectionEvent"; range: TextEntryRange }
  | { type: "ActionCommand"; action: Action };
type InterpreterCommand = EditorInput | { type: "MenusResponse"; menus: MenuResponse[] } | { type: "MountedEvent" };
type EditorEvent = EditorInput
  | { type: "DrawingEvent" | "NumericalEvent" | "AppliedEvent" | "ReadyEvent" | "PreparedEvent" | "CompletedEvent" | "CancelSearchCommand" }
  | { type: "InsertCommand"; text: string }
  | { type: "InstallEvent"; source: string; path: string }
  | { type: "GeneratedEvent"; source: string; modal: boolean }
  | { type: "DecisionCommand"; choice: "Save" | "Discard" | "Cancel" }
  | { type: "SavedEvent"; path: string }
  | { type: "ErrorEvent" | "StopFailedEvent"; message: string }
  | { type: "RunResponse"; output: string; diagnostic: bridge.InterpreterResult["diagnostic"] }
  | { type: "MatchEvent"; search?: Search; positions: number[] }
  | { type: "ReplaceCommand"; answer: "Yes" | "No" | "All" | "Cancel" };
interface EditorResponse {
  source: string; range: TextEntryRange; filename: string; dirty: boolean;
  showSymbols: boolean; scanning: boolean; search: Search; terms: string[]; replacements: string[];
  prompt: string | null; searching: "Find" | "Replace" | null; operation: string; menu: { busy: boolean };
}
type NativeCommand =
  | { type: "SaveCommand"; alternate: boolean }
  | { type: "PrepareCommand"; open: boolean; save: boolean }
  | { type: "RunCommand"; evaluate: boolean; source: string }
  | { type: "ClipboardCommand"; text: string | null; cut: boolean }
  | { type: "NumericalCommand" | "DrawingCommand" | "HelpCommand" };
type HostCommand = NativeCommand | { type: "CloseCommand" } | { type: "StopCommand" } |
  { type: "AgainCommand" } | { type: "RefreshCommand" };
type DispatchResponse = { editor: EditorResponse; command: HostCommand | null };

export function InterpreterWindow(props: Props)
{
  const [session, ready] = useState<InterpreterSession>();
  const [failure, fail] = useState("");
  useEffect(() => {
    let instance: InterpreterSession | undefined;
    try {
      instance = new InterpreterSession();
      ready(instance);
    } catch (reason) { fail(String(reason)); }
    return () => { instance?.free(); };
  }, []);
  if (session) { return <WindowSession {...props} session={session} />; }
  return props.visible ? <span role={failure ? "alert" : "status"}>{failure || "Connecting…"}</span> : null;
}

function WindowSession({ session, visible, activation, document, analysis, generated, helpAvailable, onDraw, onApplyValues, onClose }:
  Props & { session: InterpreterSession })
{
  const host = useRef<HTMLDivElement>(null);
  const [panel, setPanel] = useState<HTMLElement | null>(null);
  const [state, update] = useState<EditorResponse>(() => JSON.parse(session.dispatch("null")).editor);
  const mounted = useRef(true);
  useLayoutEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  const [menus, setMenus] = useState<MenuResponse[]>([]);
  const { source, range, dirty, filename, showSymbols, scanning, search, terms, replacements, searching, prompt } = state;
  const [drawing, setDrawing] = useState<DrawingPreferencesInfo>();
  const [numerical, setNumerical] = useState<bridge.NumericalInfo>();
  const [proposal, setProposal] = useState<bridge.InterpreterProposal>();

  const [symbols, setSymbols] = useState<bridge.InterpreterSymbol[]>();
  const [symbolError, setSymbolError] = useState("");
  const [symbolRevision, setSymbolRevision] = useState(0);
  const stopping = useRef<Promise<void> | null>(null);
  const seen = useRef<Program | undefined>(undefined);
  const modal = !!drawing || !!numerical || !!proposal;
  const busy = state.menu.busy || modal;
  const focus = () => panel?.querySelector("textarea")?.focus();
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
  useLayoutEffect(() => {
    if (!visible || !panel) { return; }
    const fit = () => fit_interpreter(panel);
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(panel);
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [visible, panel]);

  useEffect(() => {
    if (!visible) { return; }
    if (generated && generated !== seen.current) {
      seen.current = generated;
      send({ type: "GeneratedEvent", source: generated.source, modal });
    } else if (!busy && !prompt && !searching && !scanning) {
      send({ type: "ReadyEvent" });
    }
  }, [visible, generated, modal, busy, prompt, searching, scanning]);

  function setError(message: string) { send({ type: "ErrorEvent", message }); }
  function find(parameters?: Search) {
    const positions = matches(source, range, parameters ?? { ...search, backward: false, caret: true });
    send({ type: "MatchEvent", search: parameters, positions });
  }

  async function save(alternate: boolean) {
    const path = await bridge.saveInterpreter(source, alternate);
    if (path) send({ type: "SavedEvent", path });
    return !!path;
  }

  async function native(command: NativeCommand) {
    switch (command.type) {
      case "SaveCommand": await save(command.alternate); return;
      case "PrepareCommand": {
        if (command.save && !(await save(false))) return;
        if (command.open) {
          const file = await bridge.openInterpreter();
          if (file) send({ type: "InstallEvent", source: file.source, path: file.path });
        } else {
          await bridge.newInterpreter();
          send({ type: "PreparedEvent" });
        }
        return;
      }
      case "RunCommand": {
        try {
          const answer = await bridge.runInterpreter(command.source, command.evaluate);
          send({ type: "RunResponse", output: answer.output, diagnostic: answer.diagnostic });
          if (answer.diagnostic) return;
          focus();
          if (showSymbols) refreshSymbols();
          if (answer.analysis?.result) onDraw(answer.analysis);
          if (!command.evaluate && !stopping.current && answer.proposal?.changes.length) setProposal(answer.proposal);
        } finally {
          if (stopping.current) await stopping.current;
          stopping.current = null;
        }
        return;
      }
      case "ClipboardCommand": {
        if (command.text === null) {
          const text = await navigator.clipboard.readText();
          if (text) send({ type: "InsertCommand", text });
        } else {
          await navigator.clipboard.writeText(command.text);
          if (command.cut) send({ type: "InsertCommand", text: "" });
          else focus();
        }
        return;
      }
      case "NumericalCommand": setNumerical(await bridge.openNumericalFormat()); focus(); return;
      case "DrawingCommand": setDrawing(await bridge.openInterpreterDrawing()); focus(); return;
      case "HelpCommand": return bridge.helpInterpreter();
    }
  }

  function send(event: EditorEvent) {
    if (!mounted.current) return;
    const { editor, command }: DispatchResponse = JSON.parse(session.dispatch(JSON.stringify(event)));
    update(editor);
    if (!command) return;
    switch (command.type) {
      case "CloseCommand": return onClose();
      case "RefreshCommand": return refreshSymbols();
      case "AgainCommand": return find();
      case "StopCommand":
        stopping.current = bridge.stopInterpreter().catch(reason => {
          stopping.current = null;
          send({ type: "StopFailedEvent", message: String(reason) });
        });
        return;
      default:
        void native(command).catch(reason => setError(String(reason))).finally(() => send({ type: "CompletedEvent" }));
    }
  }

  function dispatch(command: InterpreterCommand) {
    switch (command.type) {
      case "MenusResponse": return setMenus(command.menus);
      case "MountedEvent": return setPanel(host.current?.querySelector<HTMLElement>(".interpreter-window") ?? null);
      default: return send(command);
    }
  }

  return <><div ref={host} style={{ display: "contents" }}>
    <Rsx view="InterpreterWindow" send={dispatch} snapshot={{
      visible, activation, editor: state, operation: state.operation, helpAvailable,
      name: document.name, symbolError, symbolsLoaded: !!symbols, menu: { ...state.menu, busy },
    }} slots={{
      menu: <MenuBar label="Interpreter menu" menus={menus.map(group => ({ ...group, accelerator: 0,
        items: group.items.map(({ action, ...item }) => ({ ...item, run: () => send({ type: "ActionCommand", action }) })),
      }))} />,
      symbols: symbols && <InterpreterSymbols symbols={symbols} disabled={busy}
        onInsert={symbol => send({ type: "InsertCommand", text: symbolText(symbol) })} />,
    }} />
  </div>
  {visible && drawing && <DrawingPreferencesDialog interpreter initial={drawing} changePreferences={bridge.changeInterpreterDrawing}
    onClose={accepted =>
    {
      setDrawing(undefined);
      if (accepted) { send({ type: "DrawingEvent" }); }
    }} />}
  {visible && numerical && <NumericalFormatDialog initial={numerical} onClose={() => setNumerical(undefined)}
    onChanged={() =>
    {
      send({ type: "NumericalEvent" });
      if (showSymbols) { refreshSymbols(); }
    }} />}
  {visible && proposal && <ComponentValuesDialog proposal={proposal} onCancel={() => setProposal(undefined)}
    onApply={snapshot =>
    {
      onApplyValues(snapshot);
      setProposal(undefined);
      send({ type: "AppliedEvent" });
      if (showSymbols) { refreshSymbols(); }
    }} />}
  {visible && prompt && <Dialog title="Replace Interpreter program?" busy={busy} error="" showHelp={false}
    helpAvailable={false} initialFocus="footer button[type=button]" onCancel={() => send({ type: "DecisionCommand", choice: "Cancel" })}
    onSubmit={() => send({ type: "DecisionCommand", choice: "Discard" })} submitLabel={dirty ? "Discard changes" : "Replace"}
    actions={dirty && <button type="button" onClick={() => send({ type: "DecisionCommand", choice: "Save" })}>Save first</button>}>
    <p>{dirty && filename + " has unsaved changes. "}{prompt}</p>
  </Dialog>}
  {visible && searching && <InterpreterSearch initial={search} terms={terms} replacements={replacements}
    replace={searching === "Replace"} onSubmit={find} onCancel={() => send({ type: "CancelSearchCommand" })} />}
  {visible && scanning && <Dialog title="Replace this match?" showHelp={false} helpAvailable={false} busy={false} error=""
    onCancel={() => send({ type: "ReplaceCommand", answer: "Cancel" })}
    onSubmit={() => send({ type: "ReplaceCommand", answer: "Yes" })} submitLabel="Yes"
    actions={<><button type="button" onClick={() => send({ type: "ReplaceCommand", answer: "No" })}>No</button>
      <button type="button" onClick={() => send({ type: "ReplaceCommand", answer: "All" })}>Yes to all</button></>}>
    <p>Replace “{source.slice(range.start, range.end)}” with “{search.replacement}”?</p>
  </Dialog>}</>;
}
