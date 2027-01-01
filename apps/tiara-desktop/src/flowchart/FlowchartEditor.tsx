import { useEffect, useEffectEvent, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { Icon } from "../Icon";
import { flowchart, type BlockSpec, type FlowAction, type FlowView, type Leave } from "./bridge";
import { changes, names, palette, type Fields } from "./blocks";
import { Diagram } from "./Diagram";
import { GeneratedCode } from "./GeneratedCode";
import { Inspector } from "./Inspector";
import "./flowchart.css";

export function FlowchartIcon() {
  return <svg className="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect x="7" y="2" width="10" height="5" rx="2.5" />
    <path d="M12 7v3l5 4-5 4-5-4 5-4m0 8v4m5-8h4v8h-4" />
  </svg>;
}

type EditorCommand =
  | { type: "new" | "open" | "save" | "saveAs" | "undo" | "redo" | "dismiss" }
  | { type: "target"; target: FlowView["target"] }
  | { type: "place"; index: number | null };

const blocks = palette.map(({ kind }) => ({ kind, name: names[kind] }));

interface Props {
  view: FlowView;
  active: boolean;
  visible: boolean;
  request?: Leave;
  canApply: boolean;
  runCircuit: <T>(action: () => Promise<T>) => Promise<T>;
  onChange: (view: FlowView) => void;
  onBusy: (busy: boolean) => void;
  onDraft: (dirty: boolean) => void;
  flushDraft: () => Promise<void>;
  onClose: () => void;
}

export function FlowchartEditor({ view, active, visible, request, canApply, runCircuit, onChange, onBusy, onDraft, flushDraft, onClose }: Props) {
  const [selectedId, select] = useState<number>();
  const [place, setPlace] = useState<BlockSpec | null>(null);
  const [draft, setDraft] = useState<Fields | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [prompt, setPrompt] = useState<Leave>();
  const locked = useRef(false);
  const lastRequest = useRef(request);
  const { link } = view;
  const propertiesOnly = view.version === 111;
  const component = link?.component || "MCU #" + link?.id;
  const saveLabel = link ? "Apply to " + component : "Save";
  const reselect = !canApply ? "Select " + component + " in its schematic to apply changes, or save a copy." : "";
  const selected = view.blocks.find(block => block.id === selectedId);
  const dirty = view.dirty || !!draft;
  function edit(next: Fields | null) {
    if (!!next !== !!draft) { onDraft(!!next); }
    setDraft(next);
    setError("");
  }

  async function issue(current: FlowView, action: FlowAction) {
    if (action.type === "save" && current.link) {
      await flushDraft();
      return runCircuit(() => flowchart(current, action));
    }
    return flowchart(current, action);
  }

  // Advance the revision after every accepted change. A later validation
  // error leaves the remaining draft visible, including after a cancelled save.
  async function run(action?: FlowAction, saveFirst = false) {
    if (locked.current) { return; }
    if (!canApply && (saveFirst || action?.type === "save")) { setError(reselect); return; }
    locked.current = true;
    setBusy(true); onBusy(true); setError(""); setPrompt(undefined);
    try {
      let current = view;
      if (draft && selected && (!action || saveFirst || action.type === "save" || action.type === "saveAs")) {
        for (const change of changes(selected, draft, view.target)) {
          const next = await flowchart(current, change);
          if (!next) { return; }
          current = next; onChange(next);
        }
        edit(null);
      }
      if (!action) { return; }
      if (saveFirst) {
        const saved = await issue(current, { type: "save" });
        if (!saved) { return; }
        current = saved; onChange(saved);
      }
      // Reverting fields may still be clearing the native unsaved-changes guard.
      if ("discard" in action) { await flushDraft(); }
      const result = await issue(current, action);
      if (action.type === "close") { onClose(); return; }
      if (!result) { return; }
      if (action.type === "new" || action.type === "open" || action.type === "openMcu") {
        setDraft(null); select(undefined); setPlace(null);
      } else if (action.type === "add") {
        const ids = new Set(current.blocks.map(b => b.id));
        select(result.blocks.find(b => !ids.has(b.id))?.id);
        setPlace(null);
      } else if (action.type === "move") {
        select(action.id);
      } else if (!result.blocks.some(b => b.id === selectedId)) {
        select(undefined);
      }
      onChange(result);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      locked.current = false;
      setBusy(false); onBusy(false);
    }
  }

  function leave(next: Leave | "open" | "new") {
    if (locked.current) { return; }
    const action = typeof next === "string" ? { type: next, discard: false } : next;
    if (dirty) { setPrompt(action); }
    else { void run(action); }
  }
  useEffect(() => {
    if (request && request !== lastRequest.current) {
      lastRequest.current = request;
      leave(request);
    }
  }, [request]);

  const keys = useEffectEvent((event: KeyboardEvent) => {
    if (!active || !visible || prompt || event.defaultPrevented || event.altKey || document.querySelector("dialog[open]")) { return; }
    const field = event.target instanceof Element && event.target.closest("input,textarea,select,[contenteditable=true]");
    const key = event.key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      if ((field && (key === "z" || key === "y")) || !["s", "o", "n", "z", "y"].includes(key)) { return; }
      event.preventDefault();
      if (event.repeat || busy) { return; }
      if (key === "n") { leave("new"); }
      if (key === "o") { leave("open"); }
      if (key === "s") { void run({ type: event.shiftKey ? "saveAs" : "save" }); }
      if (draft) { return; }
      if (key === "z" && !event.shiftKey && view.canUndo) { void run({ type: "undo" }); }
      if ((key === "y" || (key === "z" && event.shiftKey)) && view.canRedo) { void run({ type: "redo" }); }
    } else if (!busy && key === "escape") {
      if (place) { setPlace(null); }
      else if (draft) { edit(null); }
      else { select(undefined); setError(""); }
    }
  });
  useEffect(() => {
    // Nested RSX slots stop bubbling at their boundary. Capture shortcuts
    // before the inspector, diagram or code pane isolates its DOM events.
    const listener = (e: KeyboardEvent) => keys(e);
    window.addEventListener("keydown", listener, true);
    return () => window.removeEventListener("keydown", listener, true);
  }, []);

  function send(command: EditorCommand) {
    switch (command.type) {
      case "new": case "open": leave(command.type); break;
      case "place": setPlace(command.index === null ? null : palette[command.index]); break;
      case "dismiss": setError(""); break;
      case "target": void run(command); break;
      default: void run({ type: command.type });
    }
  }

  return <Rsx<EditorCommand> view="FlowchartEditor" send={send}
    snapshot={{ busy, canApply, draft: !!draft, propertiesOnly, saveLabel, reselect, component, link,
      canUndo: view.canUndo, canRedo: view.canRedo, notice: view.notice, problem: view.problem,
      blockCount: view.blocks.length, connectionCount: view.connections.length, target: view.target,
      place: place?.kind, blocks, error }}
    slots={{
      open: <Icon name="open" />, save: <Icon name="save" />, undo: <Icon name="undo" />,
      redo: <Icon name="redo" />, close: <Icon name="close" />,
      diagram: <Diagram key={view.session} view={view} selected={selected} select={id => { select(id); setError(""); }}
        place={propertiesOnly ? null : place} movable={!propertiesOnly} locked={busy || !!draft} run={run} />,
      inspector: selected && <Inspector block={selected} view={view} draft={draft} edit={edit} busy={busy}
        propertiesOnly={propertiesOnly} run={run} />,
      code: <GeneratedCode view={view} block={selected?.id} disabled={busy || !!draft}
        onExport={format => void run({ type: "export", format })} />,
      prompt: prompt && <Dialog title="Save flowchart changes?" busy={busy} error="" showHelp={false}
      helpAvailable={false} submitLabel={saveLabel} submitDisabled={!canApply} onCancel={() => setPrompt(undefined)}
      onSubmit={() => void run({ ...prompt, discard: true }, true)}
      actions={<button type="button" onClick={() => void run({ ...prompt, discard: true })}>Discard</button>}>
      {reselect ? "Cancel to return to the chart and save a copy, or discard the changes to " + component + "." :
        <>{link ? "Apply changes to " + component : "Save changes to " + view.name} before {prompt.type === "open" ? "opening another file" :
        prompt.type === "openMcu" ? "opening the selected MCU chart" : prompt.type === "new" ? "creating a new chart" : "closing"}?
          {link && " Save the schematic afterward to keep your changes."}</>}
      </Dialog>,
    }} />;
}
