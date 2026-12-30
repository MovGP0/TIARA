import { useEffect, useEffectEvent, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { Icon } from "../Icon";
import { flowchart, type BlockSpec, type FlowAction, type FlowView } from "./bridge";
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

type Leave = "new" | "open" | "close";
type Mode = "Flowchart" | "Split" | "Code";

interface Props {
  view: FlowView;
  active: boolean;
  visible: boolean;
  closeRequest: number;
  onChange: (view: FlowView) => void;
  onBusy: (busy: boolean) => void;
  onDraft: (dirty: boolean) => void;
  flushDraft: () => Promise<void>;
  onClose: () => void;
}

export function FlowchartEditor({ view, active, visible, closeRequest, onChange, onBusy, onDraft, flushDraft, onClose }: Props) {
  const [mode, setMode] = useState<Mode>("Flowchart");
  const [selectedId, select] = useState<number>();
  const [place, setPlace] = useState<BlockSpec | null>(null);
  const [draft, setDraft] = useState<Fields | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [prompt, setPrompt] = useState<Leave>();
  const locked = useRef(false);
  const lastClose = useRef(closeRequest);
  const selected = view.blocks.find(block => block.id === selectedId);
  const dirty = view.dirty || !!draft;
  function edit(next: Fields | null) {
    if (!!next !== !!draft) { onDraft(!!next); }
    setDraft(next);
    setError("");
  }

  // Advance the revision after every accepted change. A later validation
  // error leaves the remaining draft visible, including after a cancelled save.
  async function run(action?: FlowAction, saveFirst = false) {
    if (locked.current) { return; }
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
        const saved = await flowchart(current, { type: "save" });
        if (!saved) { return; }
        current = saved; onChange(saved);
      }
      // Reverting fields may still be clearing the native unsaved-changes guard.
      if ("discard" in action) { await flushDraft(); }
      const result = await flowchart(current, action);
      if (action.type === "close") { onClose(); return; }
      if (!result) { return; }
      if (action.type === "new" || action.type === "open") {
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

  function leave(type: Leave) {
    if (locked.current) { return; }
    if (dirty) { setPrompt(type); }
    else { void run({ type, discard: false }); }
  }
  useEffect(() => {
    if (closeRequest !== lastClose.current) {
      lastClose.current = closeRequest;
      leave("close");
    }
  }, [closeRequest]);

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
    const listener = (e: KeyboardEvent) => keys(e);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  return <section className="fc-editor" aria-label="Flowchart Editor" aria-busy={busy} data-mode={mode}>
    <div className="fc-bar">
      <button type="button" disabled={busy} onClick={() => leave("new")} title="New flowchart (Ctrl+N)">
        <span className="fc-new">+</span>New</button>
      <button type="button" disabled={busy} onClick={() => leave("open")} title="Open flowchart (Ctrl+O)">
        <Icon name="open" />Open…</button>
      <button type="button" disabled={busy} onClick={() => void run({ type: "save" })} title="Save flowchart (Ctrl+S)">
        <Icon name="save" />Save</button>
      <button type="button" disabled={busy} onClick={() => void run({ type: "saveAs" })} title="Save a copy (Ctrl+Shift+S)">Save as…</button>
      <span className="fc-divider" />
      <button type="button" disabled={!view.canUndo || !!draft || busy} onClick={() => void run({ type: "undo" })}
        aria-label="Undo" title="Undo (Ctrl+Z)"><Icon name="undo" /></button>
      <button type="button" disabled={!view.canRedo || !!draft || busy} onClick={() => void run({ type: "redo" })}
        aria-label="Redo" title="Redo (Ctrl+Y)"><Icon name="redo" /></button>
      <span className="toolbar-spacer" />
      <div className="fc-segment" role="group" aria-label="Editor view">
        {(["Flowchart", "Split", "Code"] as const).map(item =>
          <button type="button" key={item} aria-pressed={mode === item} disabled={item === "Code" && !!draft}
            onClick={() => { setMode(item); setPlace(null); }}>{item}</button>)}
      </div>
    </div>
    <div className="fc-body">
      {mode !== "Code" && <div className="fc-chart">
        <div className="fc-palette" role="group" aria-label="Place a block">
          <strong>Blocks</strong>
          {palette.map(spec => <button key={spec.kind} type="button" disabled={busy || !!draft}
            aria-pressed={place?.kind === spec.kind} title={"Place " + names[spec.kind]}
            aria-label={spec.kind === "code" ? "Assembly block" : undefined}
            onClick={() => setPlace(place?.kind === spec.kind ? null : spec)}>
            <svg viewBox="0 0 24 20" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
              <path d={icons[spec.kind]} />
            </svg>{names[spec.kind]}</button>)}
        </div>
        <Diagram key={view.session} view={view} selected={selected} select={id => { select(id); setError(""); }}
          place={place} locked={busy || !!draft} run={run} />
        {selected && <Inspector block={selected} view={view} draft={draft} edit={edit} busy={busy} run={run} />}
      </div>}
      {mode !== "Flowchart" && <GeneratedCode view={view} block={selected?.id} disabled={busy || !!draft}
        onExport={format => void run({ type: "export", format })} />}
    </div>
    {error && <div role="alert" className="fc-error">{error}
      <button type="button" aria-label="Dismiss error" onClick={() => setError("")}><Icon name="close" /></button></div>}
    <footer>
      <span>{view.blocks.length} blocks</span><span>{view.connections.length} connections</span>
      <span role="status">{busy ? "Working…" : draft ? "Apply or revert the block changes." :
        view.notice || (mode === "Flowchart" && view.problem) || (mode !== "Code" && "Select a block to edit it. Drag to move.")}</span>
      <label className="fc-device" title="Compiler target for this session only. TFC files do not store this setting.">
        <select aria-label="Target MCU" value={view.target} disabled={busy || !!draft}
          onChange={event => void run({ type: "target", target: event.target.value as FlowView["target"] })}>
          <option>PIC16F84A</option><option>PIC16F73</option>
        </select> · 4 MHz
      </label>
    </footer>
    {prompt && <Dialog title="Save flowchart changes?" busy={busy} error="" showHelp={false}
      helpAvailable={false} submitLabel="Save" onCancel={() => setPrompt(undefined)}
      onSubmit={() => void run({ type: prompt, discard: true }, true)}
      actions={<button type="button" onClick={() => void run({ type: prompt, discard: true })}>Discard</button>}>
      Save changes to {view.name} before {prompt === "open" ? "opening another file" :
        prompt === "new" ? "creating a new chart" : "closing"}?
    </Dialog>}
  </section>;
}

const icons = {
  start: "M8 4h8a6 6 0 0 1 0 12H8A6 6 0 0 1 8 4Z M10 7l4 3-4 3Z",
  stop: "M8 4h8a6 6 0 0 1 0 12H8A6 6 0 0 1 8 4Z M10 8h4v4h-4Z",
  delay: "M3 3h10a7 7 0 0 1 0 14H3Z M11 6v5h4",
  testBit: "M2 10l10-8 10 8-10 8Z",
  assign: "M3 3h18v14H3Z M8 8h8M8 12h8",
  copy: "M9 3h12v10H9Z M15 14v3H3V7h5",
  add: "M3 3h18v14H3Z M8 10h8M12 6v8",
  writeVariable: "M6 3h16l-4 14H2Z M9 7l2 6h1l4-6",
  read: "M6 3h16l-4 14H2Z M8 10h8l-3-3m3 3-3 3",
  write: "M6 3h16l-4 14H2Z M16 10H8l3-3m-3 3 3 3",
  code: "M7 5l-5 5 5 5m10-10 5 5-5 5m-3-13-4 16",
};
