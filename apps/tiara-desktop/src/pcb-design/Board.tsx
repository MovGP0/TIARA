import { useLayoutEffect, useState } from "react";
import { useModal, trapFocus } from "../shared/modal";
import { Canvas, type Tool } from "./Canvas";
import { padCenter, xy } from "./geometry";
import { NetEditor } from "./NetEditor";
import { defaults, format, trackWidth } from "./rules";
import type { DesignProps, Edit, Land, Layer, Layout, Package, Point } from "./types";

const origins = { installation: "Installation", catalog: "User catalog", session: "Session" };

function Size({ layout, resize }: { layout: Layout; resize: (width: number, height: number) => void })
{
  const [width, setWidth] = useState(String(layout.width));
  const [height, setHeight] = useState(String(layout.height));
  return <form className="pcb-row pcb-size" onSubmit={event => { event.preventDefault(); resize(Number(width), Number(height)); }}>
    <label>Width<input type="number" step="any" min={1} max={2000} required value={width} onChange={event => setWidth(event.target.value)} /></label>
    <label>Height<input type="number" step="any" min={1} max={2000} required value={height} onChange={event => setHeight(event.target.value)} /></label>
    <button disabled={Number(width) === layout.width && Number(height) === layout.height}>Resize</button>
  </form>;
}

export function Board({ view, layout, send, close, busy, error }: DesignProps & { layout: Layout })
{
  const ref = useModal('[data-command="select"]');
  // Undo can disable its own button. Keep keyboard focus in this workspace
  // when the browser drops it to the document body after a command.
  useLayoutEffect(() =>
  {
    if (!busy && (document.activeElement === document.body || document.activeElement?.matches(":disabled")))
    {
      ref.current?.focus();
    }
  }, [busy, view, ref]);
  const [tool, setTool] = useState<Tool>("select");
  const [reference, setReference] = useState(layout.parts.find(part => !part.at)?.reference ?? layout.parts[0]?.reference);
  const [net, setNet] = useState("");
  const [track, setTrack] = useState<number>();
  const [draft, setDraft] = useState<Point[]>([]);
  const [hint, setHint] = useState("");
  const [editing, setEditing] = useState(false);
  const [layer, setLayer] = useState<Layer>("front");
  const rules = layout.rules ?? defaults;
  const copper = rules.layers > 1 ? layer : "front";
  const selectedTrack = track === undefined ? undefined : layout.tracks[track];
  const selected = layout.parts.find(part => part.reference === reference);
  const unplaced = layout.parts.filter(part => !part.at).length;
  const nets = [...new Set(layout.parts.flatMap(part => part.pads.flatMap(pad => pad.net ? [pad.net] : [])))].sort();
  const routing = draft.length > 0;
  const instruction = tool === "select" ? "Drag parts to move. Select a pad to highlight its net. Drag the board to pan."
    : tool === "place" ? "Click the board to place " + reference + ". Esc cancels."
      : routing ? "Click to add a bend or select a second pad on " + net + ". Esc cancels."
        : "Select the starting pad for the trace. Esc cancels.";

  function mode(value: Tool)
  {
    setTool(value); setTrack(undefined); setDraft([]); setHint("");
  }
  function select(part: Package)
  {
    mode(part.at ? "select" : "place"); setReference(part.reference); setNet("");
  }
  async function edit(change: Edit)
  {
    const next = await send({ kind: "edit", edit: change });
    if (next)
    {
      mode("select");
      if (change.kind === "rules") { setEditing(false); }
      if (change.kind === "place") { setReference(change.reference); }
    }
  }
  function place(part: Package, at: Point | null, rotation = part.rotation)
  {
    void edit({ kind: "place", reference: part.reference, at, rotation });
  }
  function onPoint(point: Point)
  {
    if (tool === "place" && selected) { place(selected, point); }
    else if (tool === "route" && routing) { setHint(""); setDraft([...draft, point]); }
    else if (tool === "select") { mode("select"); setNet(""); }
  }
  function onPad(part: Package, pad: Land)
  {
    if (tool !== "route")
    {
      select(part); setNet(pad.net ?? "");
      setHint(part.reference + " · Pad " + (pad.number || "hole") + " · " + (pad.net ?? "Not connected"));
      return;
    }
    if (!pad.net || pad.kind === "np_thru_hole")
    {
      setHint("Choose an electrical pad with an assigned net."); return;
    }
    if (copper === "back" && pad.kind !== "thru_hole")
    {
      setHint("Choose a plated through-hole pad for back copper."); return;
    }
    if (routing && net !== pad.net) { setHint("Choose another pad on " + net + "."); return; }
    const at = padCenter(part, pad);
    setHint("");
    if (!routing) { setNet(pad.net); setDraft([at]); }
    else if (at[0] === draft[0][0] && at[1] === draft[0][1]) { setHint("Choose a different pad."); }
    else if (copper === "back") { void edit({ kind: "routeOn", net, points: [...draft, at], layer: copper }); }
    else { void edit({ kind: "route", net, points: [...draft, at] }); }
  }
  function history(kind: "undo" | "redo")
  {
    if (kind === "undo" && routing) { setHint(""); setDraft(draft.slice(0, -1)); return; }
    if (routing || !(kind === "undo" ? view.canUndo : view.canRedo)) { return; }
    void send({ kind }).then(next => { if (next) { mode("select"); } });
  }
  function escape()
  {
    if (busy) { return; }
    if (tool !== "select") { mode("select"); }
    else { close(); }
  }
  function keyboard(event: React.KeyboardEvent<HTMLDialogElement>)
  {
    event.stopPropagation();
    trapFocus(event, ref.current!);
    if (event.key === "Escape") { event.preventDefault(); if (!event.repeat) { escape(); } return; }
    if (event.key === "F4" && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey)
    {
      event.preventDefault();
      if (!busy && !routing && !event.repeat) { setEditing(true); }
      return;
    }
    if (event.key === "F5") { event.preventDefault(); }
    const key = event.key.toLowerCase();
    if (!event.ctrlKey && !event.metaKey) { return; }
    if (event.target instanceof HTMLInputElement && (key === "z" || key === "y")) { return; }
    if (!["p", "n", "o", "s", "z", "y"].includes(key)) { return; }
    event.preventDefault();
    if (busy || event.repeat) { return; }
    if (key === "s" && !routing) { void send({ kind: event.shiftKey ? "saveAs" : "save" }); }
    if (key === "y" || key === "z") { history(key === "y" || event.shiftKey ? "redo" : "undo"); }
  }

  return <><dialog ref={ref} className="workbench-dialog pcb-board" tabIndex={-1} aria-label="PCB Design" aria-busy={busy}
    onKeyDown={keyboard} onCancel={event => { event.preventDefault(); escape(); }}>
    <header>
      <h2>PCB Design <span>{view.name}{view.dirty ? " • Unsaved" : ""}</span></h2>
      <button aria-label="Close PCB Design" onClick={close} disabled={busy}>×</button>
    </header>
    <fieldset className="pcb-controls" disabled={busy}>
      <div className="pcb-toolbar">
        <button data-command="select" aria-pressed={tool === "select"} onClick={() => mode("select")}>Select</button>
        <button aria-pressed={tool === "route"} onClick={() => mode(tool === "route" ? "select" : "route")}>Route</button>
        <i />
        <button disabled={!routing && !view.canUndo} onClick={() => history("undo")}>Undo</button>
        <button disabled={routing || !view.canRedo} onClick={() => history("redo")}>Redo</button>
        <i />
        <button disabled={routing} title="Edit board rules and net widths (F4)" aria-keyshortcuts="F4" onClick={() => setEditing(true)}>Net Editor…</button>
        <button disabled={routing || !unplaced} title="Place remaining components" onClick={() => void edit({ kind: "autoPlace" })}>Auto-place</button>
        <button disabled={routing || !!unplaced} title="Keep existing copper and route remaining nets" onClick={() => void edit({ kind: "autoRoute" })}>Auto-route</button>
        <button disabled={routing || !layout.tracks.length} onClick={() => void edit({ kind: "clearTracks" })}>Clear tracks</button>
        <span className="toolbar-spacer" />
        <button disabled={routing} onClick={() => void send({ kind: "save" })}>Save</button>
        <button disabled={routing} onClick={() => void send({ kind: "saveAs" })}>Save as…</button>
        <button disabled={routing} className="primary" onClick={() => void send({ kind: "export" })}>Export KiCad…</button>
      </div>
      <div className="pcb-main">
        <Canvas key={layout.width + "/" + layout.height} layout={layout} selected={selected} track={track} tool={tool} net={net}
          draft={draft} layer={copper} busy={busy} onPad={onPad} onPart={select} onPoint={onPoint} onMove={place}
          onTrack={index => { mode("select"); setTrack(index); setNet(layout.tracks[index].net); }} />
        <div className="pcb-inspector">
          <section>
            <h3>Board <span>mm</span></h3>
            <fieldset disabled={routing}>
              <Size key={layout.width + "/" + layout.height} layout={layout} resize={(width, height) => void edit({ kind: "resize", width, height })} />
              <small>{rules.layers} copper layer{rules.layers !== 1 && "s"} · {format(rules.grid)} mm grid</small>
              <button onClick={() => void send({ kind: "saveTemplate" })}>Save template…</button>
              <small>Includes size, routing defaults and classes. Net assignments stay in this project.</small>
            </fieldset>
          </section>
          <section>
            <h3>Components <span>{layout.parts.length - unplaced} of {layout.parts.length} placed</span></h3>
            <select aria-label="Component" value={reference} disabled={routing} onChange={event => select(layout.parts[event.target.selectedIndex])}>
              {layout.parts.map(part => <option key={part.reference} value={part.reference}>
                {part.reference} · {part.value}{!part.at && " (unplaced)"}
              </option>)}
            </select>
            {selected && <>
              <small>{selected.footprint}</small>
              {selected.fpl && <small>{origins[selected.fpl.origin]} · {selected.fpl.library} · record {selected.fpl.record}</small>}
              <small>{selected.at ? xy(selected.at) : "Unplaced"} · {selected.rotation}°</small>
              <fieldset disabled={routing} className="pcb-row">
                <button aria-pressed={tool === "place"} onClick={() => mode(tool === "place" ? "select" : "place")}>
                  {selected.at ? "Move" : "Place"}</button>
                <button onClick={() => place(selected, selected.at, (selected.rotation + 90) % 360)}>Rotate 90°</button>
                <button disabled={!selected.at} onClick={() => place(selected, null)}>Unplace</button>
              </fieldset>
            </>}
          </section>
          <section>
            <h3>Copper <span>{layout.tracks.length} track{layout.tracks.length !== 1 && "s"}</span></h3>
            {rules.layers > 1 && <div className="pcb-layers" role="group" aria-label="Routing layer">
              {(["front", "back"] as const).map(side =>
                <button key={side} disabled={routing} aria-pressed={copper === side} className={side}
                  onClick={() => { setLayer(side); setTrack(undefined); setHint(""); }}>{side === "front" ? "Front" : "Back"}</button>)}
            </div>}
            <select aria-label="Highlight net" value={net} disabled={routing} onChange={event => { setNet(event.target.value); setTrack(undefined); setHint(""); }}>
              <option value="">All nets</option>
              {nets.map(name => <option key={name}>{name}</option>)}
            </select>
            <small>{format(trackWidth(rules, net))} mm trace · {format(rules.clearance)} mm clearance</small>
            {copper === "back" && <small>Back routes connect plated through-hole pads.</small>}
            {selectedTrack && <small>Selected track · {selectedTrack.layer === "back" ? "Back" : "Front"} · {format(selectedTrack.width)} mm</small>}
            {track !== undefined && layout.tracks[track] &&
              <button onClick={() => void edit({ kind: "removeTrack", index: track })}>Remove selected track</button>}
            {routing && <button onClick={() => mode("select")}>Cancel route</button>}
          </section>
          <section>
            <h3>Problems <span>{view.issues.length}</span></h3>
            {view.issues.length ? <ul>{view.issues.map((issue, index) => <li key={index}>{issue}</li>)}</ul> : <small>No reported problems.</small>}
          </section>
        </div>
      </div>
    </fieldset>
    {error && !editing && <p className="dialog-error" role="alert">{error}</p>}
    <footer><span role="status">{hint || instruction}</span><span>{busy ? "Working…" : view.message}</span></footer>
  </dialog>
  {editing && <NetEditor rules={rules} nets={nets} tracks={layout.tracks} busy={busy} error={error}
    cancel={() => setEditing(false)} apply={(rules, resize) => void edit({ kind: "rules", rules, resize })} />}</>;
}
