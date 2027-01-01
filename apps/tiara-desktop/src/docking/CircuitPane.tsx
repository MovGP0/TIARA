import { mainWindow, WindowMenu } from "./WindowMenu";
import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { Icon } from "../Icon";
import { placementConflict, PlacementToast } from "../PlacementToast";
import { Schematic, type SchematicHandle } from "../Schematic";
import { draftPlacementReason } from "../draftSymbols";
import type { Camera } from "../geometry";
import { palette, type Edit, type Snapshot, type Tool } from "../types";
import { useDisplayOptions } from "../editor-options/display";
import { dockEdit, dockSave, dockSnapshot } from "./ipc";
import "./circuit-pane.css";

interface Props {
  id: string;
  revision?: number;
  grouped?: boolean;
  onActivate?: () => void;
  onRedock?: () => void;
  onChanged?: (snapshot: Snapshot) => void;
  initialCamera?: Camera;
  onCameraChange?: (camera: Camera) => void;
}

const keys: Record<string, Tool> = {
  s: "select", h: "pan", w: "wire", r: "R", c: "C", l: "L", d: "D", v: "V", i: "I", g: "GND",
};

export function CircuitPane(props: Props)
{
  // Discard pending gestures and the local tool when another tab occupies this pane.
  return <Sheet key={props.id} {...props} />;
}

function Sheet({ id, revision, grouped, onActivate, onRedock, onChanged, initialCamera, onCameraChange }: Props)
{
  const schematic = useRef<SchematicHandle>(null);
  const [sheet, setSheet] = useState<Snapshot>();
  const [tool, setTool] = useState<Tool>("select");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const display = useDisplayOptions();
  const writing = useRef(false);
  const generation = useRef(0);
  const ready = !!sheet;
  const detached = !!onRedock || !!grouped;

  const refresh = useCallback(async () => {
    if (writing.current) { return; }
    const token = ++generation.current;
    try {
      const current = await dockSnapshot(id);
      if (token !== generation.current) { return; }
      if (current.documentId !== id) { throw new Error("This circuit is no longer open."); }
      setSheet(current);
      setError("");
    }
    catch (reason) {
      if (token === generation.current) { setSheet(undefined); setError(String(reason)); }
    }
  }, [id]);

  useEffect(() => { void refresh(); }, [refresh, revision]);
  useEffect(() => {
    if (detached) { window.addEventListener("focus", refresh); }
    return () => { window.removeEventListener("focus", refresh); };
  }, [detached, refresh]);
  useEffect(() => {
    if (ready && detached) { schematic.current?.focus(); }
  }, [ready, detached]);

  const editable = sheet?.access === "edit" && !busy;
  const selected = sheet?.parts.find(part => sheet.selected.includes(part.id));
  const nativeGround = sheet?.format === "tsc" && sheet.symbols.some(symbol => symbol.id === selected?.id && symbol.class === 0x203);
  const canRotate = editable && !!selected && !nativeGround;

  async function edit(action: Edit | { type: "save"; saveAs?: boolean })
  {
    if (!sheet || writing.current) { return; }
    if (!editable && !["select", "selectMany", "selectNet"].includes(action.type)) { return; }
    // Keep keyboard focus here when a toolbar button becomes disabled during IPC.
    schematic.current?.focus();
    // A refresh started before this edit must never paint over its response.
    generation.current++;
    writing.current = true;
    setBusy(true);
    setError("");
    try {
      const current = action.type === "save"
        ? await dockSave(id, sheet.interactiveOwner, action.saveAs)
        : await dockEdit(id, action, sheet.interactiveOwner);
      if (current.documentId !== id) { throw new Error("The edited circuit changed. Refresh this pane."); }
      setSheet(current);
      if (action.type === "place") { setTool("select"); }
      onChanged?.(current);
    }
    catch (reason) { setError(String(reason)); }
    finally { writing.current = false; setBusy(false); }
  }

  function choose(next: Tool)
  {
    if (next !== "select" && next !== "pan" && !editable) { return; }
    const why = draftPlacementReason(next, sheet?.format === "tsc");
    setError(why ?? "");
    setTool(why ? "select" : next);
    schematic.current?.focus();
  }

  function shortcut(event: KeyboardEvent<HTMLElement>)
  {
    // Never let a secondary canvas dispatch commands to the main active sheet.
    event.stopPropagation();
    if (event.defaultPrevented || event.nativeEvent.isComposing || event.altKey) { return; }
    const key = event.key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      if (["a", "y", "z", "s", "p", "n", "o", "r"].includes(key)) { event.preventDefault(); }
      if (!editable) { return; }
      if (key === "s" && !event.repeat) { void edit({ type: "save", saveAs: event.shiftKey }); }
      if (key === "a" && !event.shiftKey) { void edit({ type: "selectAll" }); }
      if (key === "z" && !event.shiftKey && sheet.canUndo) { void edit({ type: "undo" }); }
      if ((key === "y" || (key === "z" && event.shiftKey)) && sheet.canRedo) { void edit({ type: "redo" }); }
      return;
    }
    if (key === "f5") { event.preventDefault(); void refresh(); return; }
    if (event.target instanceof HTMLSelectElement) { return; }
    if (key === "escape") { choose("select"); }
    else if (keys[key]) { event.preventDefault(); choose(keys[key]); }
    else if (key === "delete" && editable && sheet.selected.length) { event.preventDefault(); void edit({ type: "delete" }); }
    else if (key === " " && canRotate && !(event.target as Element).closest("button")) {
      event.preventDefault(); void edit({ type: "rotate" });
    }
  }

  return <section className="circuit-pane" data-circuit-pane={id} onKeyDown={shortcut}
    aria-label={sheet?.name ?? "Circuit editor"} aria-busy={busy}>
    {onRedock && <div className="editor-tabs">
      <div role="tablist" aria-label="Detached circuit">
        <button type="button" className="editor-tab active" role="tab" aria-selected="true"
          onClick={() => schematic.current?.focus()}>
          <Icon name="circuit" /><span>{sheet?.name ?? "Circuit"}</span>
          {sheet?.modified && <span className="dirty-dot" aria-label="Unsaved changes" />}
        </button>
      </div>
      <WindowMenu disabled={busy} targets={mainWindow} move={onRedock} />
    </div>}
    {sheet && <div role="group" className="editor-toolbar" aria-label="Circuit tools">
      <div className="circuit-tools">
        {(["select", "pan", "wire"] as const).map(item =>
          <button type="button" key={item} title={item === "select" ? "Select (S)" : item === "pan" ? "Pan (H)" : "Wire (W)"}
            aria-label={item === "select" ? "Select" : item === "pan" ? "Pan" : "Wire"} aria-pressed={tool === item}
            disabled={item === "wire" && !editable} onClick={() => choose(item)}><Icon name={item === "select" ? "pointer" : item} /></button>)}
        <select aria-label="Place component" disabled={!editable} value={palette.some(part => part.kind === tool) ? tool : ""}
          onChange={event => choose(palette.find(part => part.kind === event.target.value)?.kind ?? "select")}>
          <option value="">Place…</option>
          {palette.map(({ kind, name }) => <option value={kind} key={kind}
            disabled={!!draftPlacementReason(kind, sheet.format === "tsc")}>{name}</option>)}
        </select>
        <span className="separator" />
        <button type="button" title="Save circuit (Ctrl+S) · Save as (Ctrl+Shift+S)" aria-label="Save circuit" disabled={!editable}
          onClick={event => void edit({ type: "save", saveAs: event.shiftKey })}><Icon name="save" /></button>
        <button type="button" title="Undo (Ctrl+Z)" aria-label="Undo" disabled={!editable || !sheet.canUndo}
          onClick={() => void edit({ type: "undo" })}><Icon name="undo" /></button>
        <button type="button" title="Redo (Ctrl+Y)" aria-label="Redo" disabled={!editable || !sheet.canRedo}
          onClick={() => void edit({ type: "redo" })}><Icon name="redo" /></button>
        <button type="button" title="Rotate (Space)" aria-label="Rotate clockwise" disabled={!canRotate}
          onClick={() => void edit({ type: "rotate" })}><Icon name="rotate" /></button>
        <button type="button" title="Delete selected objects (Del)" aria-label="Delete" disabled={!editable || !sheet.selected.length}
          onClick={() => void edit({ type: "delete" })}><Icon name="close" /></button>
      </div>
      {onActivate && <button type="button" className="circuit-return" aria-label="Activate circuit" title="Activate circuit in the full editor"
        disabled={busy} onClick={onActivate}>Activate<span> circuit</span></button>}
    </div>}
    {placementConflict(error) ? <PlacementToast message={error} dismiss={() => setError("")} /> :
      error && <div role="alert" className="circuit-error">
      <span>{error}</span>
      <button type="button" disabled={busy} onClick={() => void refresh()}>Refresh</button>
      {sheet && <button type="button" aria-label="Dismiss error" onClick={() => setError("")}><Icon name="close" /></button>}
    </div>}
    {sheet ? <Schematic document={sheet} controller={schematic} enabled={!busy} tool={tool} display={display}
      onEdit={edit} onEscape={() => setTool("select")} onCursor={() => {}}
      initialCamera={initialCamera} onCameraChange={onCameraChange} />
      : !error && <p role="status">Loading circuit…</p>}
  </section>;
}
