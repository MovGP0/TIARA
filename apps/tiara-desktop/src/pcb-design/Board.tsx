import { useLayoutEffect, useRef, useState } from "react";
import { usePanelState } from "../docking/panelState";
import { createPortal } from "react-dom";
import { Canvas, type Tool } from "./Canvas";
import { BoardPrint } from "./BoardPrint";
import { BoardViewer } from "./BoardViewer";
import { BackAnnotation } from "./BackAnnotation";
import { DrcResults, type Review } from "./DrcResults";
import { allVisible, LegendDialog, LegendInspector, LegendPlacement, type TextDraft } from "./Legends";
import { padCenter, xy } from "./geometry";
import { NetEditor } from "./NetEditor";
import { RoutePreview, RoutingPlan, topolaStatus } from "./RoutingPlan";
import { RouteControls } from "./RouteControls";
import { TrackEditor } from "./TrackEditor";
import { defaults, format, trackWidth } from "./rules";
import type { DesignProps, DrcIssue, Edit, Land, Layer, Layout, Package, Point, Proposal } from "./types";

const origins = { installation: "Installation", catalog: "User catalog", session: "Session" };

function Size({ layout, resize }: { layout: Layout; resize: (width: number, height: number) => void })
{
  const [width, setWidth] = usePanelState(`size.${layout.width}/${layout.height}.width`, String(layout.width));
  const [height, setHeight] = usePanelState(`size.${layout.width}/${layout.height}.height`, String(layout.height));
  return <form className="pcb-row pcb-size" onSubmit={event => { event.preventDefault(); resize(Number(width), Number(height)); }}>
    <label>Width<input type="number" step="any" min={1} max={2000} required value={width} onChange={event => setWidth(event.target.value)} /></label>
    <label>Height<input type="number" step="any" min={1} max={2000} required value={height} onChange={event => setHeight(event.target.value)} /></label>
    <button disabled={Number(width) === layout.width && Number(height) === layout.height}>Resize</button>
  </form>;
}

export function Board({ view, layout, send, close, busy, error, active }: DesignProps & { layout: Layout })
{
  const ref = useRef<HTMLDivElement>(null);
  const [placing, setPlacing] = usePanelState<TextDraft>("board.placing");
  const [tool, setTool] = usePanelState<Tool>("board.tool", "select");
  const [reference, setReference] = usePanelState("board.reference", layout.parts.find(part => !part.at)?.reference ?? layout.parts[0]?.reference);
  const [net, setNet] = usePanelState("board.net", "");
  const [track, setTrack] = usePanelState<number>("board.track");
  const [draft, setDraft] = usePanelState<Point[]>("board.draft", []);
  const [endPad, setEndPad] = usePanelState<Point>("board.endPad");
  const [hint, setHint] = usePanelState("board.hint", "");
  const [editing, setEditing] = useState(false);
  const [editingTrack, setEditingTrack] = useState(false);
  const [printing, setPrinting] = useState(false);
  const [viewing, setViewing] = useState(false);
  const [annotating, setAnnotating] = useState(false);
  const [review, setReview] = usePanelState<Review>("board.review");
  const diagnostics: DrcIssue[] = view.diagnostics ?? view.issues.map(message => ({ kind: "incomplete", message, targets: [] }));
  const [visible, setVisible] = usePanelState("board.visible", allVisible);
  const [selectedText, setSelectedText] = usePanelState<number>("board.selectedText");
  const [editingText, setEditingText] = useState<TextDraft>();
  const legends = layout.legends ?? [];
  const artwork = layout.parts.some(part => part.graphics?.length);
  const [plan, setPlan] = useState<Proposal["engine"]>();
  const [requested, setRequested] = usePanelState<string[]>("board.requested", []);
  const [accepted, setAccepted] = usePanelState("board.accepted", () => new Set(view.proposal?.tracks.map(t => t.net)));
  const proposal = view.proposal;
  const [layer, setLayer] = usePanelState<Layer>("board.layer", "front");
  const rules = layout.rules ?? defaults;
  const copper = rules.layers > 1 ? layer : "front";
  const selectedTrack = track === undefined ? undefined : layout.tracks[track];
  const selected = layout.parts.find(part => part.reference === reference);
  const unplaced = layout.parts.filter(part => !part.at).length;
  const nets = [...new Set(layout.parts.flatMap(part => part.pads.flatMap(pad => pad.net ? [pad.net] : [])))].sort();
  const routing = draft.length > 0;
  const modal = !!(editing || editingTrack || plan || editingText || printing || viewing || annotating);
  // Undo and route previews can disable their own launcher. Restore keyboard
  // ownership only in this active pane after the child dialog has closed.
  useLayoutEffect(() =>
  {
    if (active && !busy && !modal && (document.activeElement === document.body || document.activeElement?.matches(":disabled")))
    {
      ref.current?.focus({ preventScroll: true });
    }
  }, [active, busy, modal, view, placing]);
  const unavailable = topolaStatus(layout, copper, !!view.topolaAvailable, routing);
  const instruction = tool === "select" ? "Drag parts to move. Select a pad to highlight its net. Drag the board to pan."
    : tool === "text" ? "Click to place the text on the board. Esc cancels."
    : tool === "place" ? "Click the board to place " + reference + ". Esc cancels."
      : routing ? "Click to add a bend or select a second pad on " + net + ". Esc cancels."
        : "Select the starting pad for the trace. Esc cancels.";

  function mode(value: Tool)
  {
    setTool(value); setTrack(undefined); setDraft([]); setEndPad(undefined); setHint("");
    setPlacing(undefined); setSelectedText(undefined);
  }
  function addText()
  {
    setEditingText({ index: null, legend: {
      text: "", at: [layout.width / 2, layout.height / 2], height: 1.5, rotation: 0,
      layer: copper === "back" ? "backSilk" : "frontSilk", mirrored: copper === "back",
    } });
  }
  function selectText(index?: number)
  {
    mode("select"); setNet(""); setSelectedText(index);
    if (index !== undefined) { setVisible({ ...visible, [legends[index].layer]: true }); }
  }
  function placeText(value: TextDraft)
  {
    mode("text"); setNet(""); setEditingText(undefined); setPlacing(value);
  }
  function select(part: Package)
  {
    mode(part.at ? "select" : "place"); setReference(part.reference); setNet("");
  }
  function selectTrack(index: number)
  {
    mode("select");
    const item = layout.tracks[index];
    if (item) { setTrack(index); setNet(item.net); setLayer(item.layer ?? "front"); }
  }
  function inspect(index: number)
  {
    const issue = diagnostics[index];
    mode("select");
    const packageTarget = issue?.targets.find(target => "reference" in target);
    const trackTarget = issue?.targets.find(target => "track" in target);
    if (packageTarget) { setReference(packageTarget.reference); }
    setTrack(trackTarget?.track);
    setNet(issue?.net ?? "");
    setLayer(issue?.layer ?? "front");
    setReview({ index, issue });
  }
  function finishReview()
  {
    setReview(undefined);
    requestAnimationFrame(() => {
      if (ref.current?.dataset.active === "true") { ref.current.querySelector<HTMLButtonElement>('[data-command="drc"]')?.focus(); }
    });
  }
  async function propose(side: Layer, names: string[])
  {
    if (!plan || proposal || busy) { return; }
    const result = await send({ kind: plan === "topola" ? "topola" : "previewRoutes", layer: side, nets: names });
    if (result?.proposal)
    {
      mode("select"); setNet(""); setLayer(result.proposal.layer);
      setAccepted(new Set(result.proposal.tracks.map(track => track.net)));
      setRequested(names); setPlan(undefined);
    }
  }
  async function edit(change: Edit)
  {
    const next = await send({ kind: "edit", edit: change });
    if (next)
    {
      mode("select");
      if (change.kind === "rules") { setEditing(false); }
      if (change.kind === "place") { setReference(change.reference); }
      if (change.kind === "legend")
      {
        setEditingText(undefined); setNet("");
        setSelectedText(change.index ?? legends.length);
        setVisible({ ...visible, [change.legend.layer]: true });
      }
    }
  }
  function place(part: Package, at: Point | null, rotation = part.rotation)
  {
    void edit({ kind: "place", reference: part.reference, at, rotation });
  }
  function onPoint(point: Point)
  {
    if (placing)
    {
      if (point[0] < 0 || point[0] > layout.width || point[1] < 0 || point[1] > layout.height)
      {
        setHint("Choose a text center inside the board."); return;
      }
      void edit({ kind: "legend", index: placing.index, legend: { ...placing.legend, at: point } });
    }
    else if (tool === "place" && selected) { place(selected, point); }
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
    if (kind === "undo" && routing)
    {
      if (draft.length === 1) { setEndPad(undefined); }
      setHint(""); setDraft(draft.slice(0, -1)); return;
    }
    if (routing || !(kind === "undo" ? view.canUndo : view.canRedo)) { return; }
    void send({ kind }).then(next => { if (next) { mode("select"); } });
  }
  function escape()
  {
    if (busy || modal) { return; }
    if (review) { finishReview(); return; }
    if (proposal) { void send({ kind: "discardRoutes" }); return; }
    if (tool !== "select") { mode("select"); }
    else { close(); }
  }
  function keyboard(event: React.KeyboardEvent<HTMLDivElement>)
  {
    if (!active || modal) { return; }
    if (event.key === "Escape") { event.preventDefault(); if (!event.repeat) { escape(); } return; }
    if (event.key === "F7" && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey)
    {
      event.preventDefault();
      if (!busy && !routing && !placing && !proposal && !event.repeat)
      {
        if (review) { finishReview(); }
        else { inspect(0); }
      }
      return;
    }
    if (review)
    {
      if (((event.ctrlKey || event.metaKey) && ["p", "n", "o", "s", "z", "y"].includes(event.key.toLowerCase()))
        || ["F3", "F4", "F5"].includes(event.key)) { event.preventDefault(); }
      return;
    }
    if (["F3", "F4"].includes(event.key) && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey)
    {
      event.preventDefault();
      if (!busy && !routing && !placing && !proposal && !event.repeat)
      {
        if (event.key === "F3") { setViewing(true); }
        else { setEditing(true); }
      }
      return;
    }
    if (event.key === "F5") { event.preventDefault(); }
    const key = event.key.toLowerCase();
    if (!event.ctrlKey && !event.metaKey) { return; }
    if (event.target instanceof HTMLInputElement && (key === "z" || key === "y")) { return; }
    if (!["p", "n", "o", "s", "z", "y"].includes(key)) { return; }
    event.preventDefault();
    if (busy || proposal || placing || event.repeat) { return; }
    if (key === "p" && !event.shiftKey && !routing) { setPrinting(true); }
    if (key === "s" && !routing) { void send({ kind: event.shiftKey ? "saveAs" : "save" }); }
    if (key === "y" || key === "z") { history(key === "y" || event.shiftKey ? "redo" : "undo"); }
  }

  return <><div ref={ref} className="pcb-board" tabIndex={-1} data-active={active} onKeyDown={keyboard}>
    <h2>{view.name}{view.dirty && <span>Unsaved</span>}</h2>
    <fieldset className="pcb-controls" disabled={busy}>
      <fieldset className="pcb-toolbar" disabled={!!proposal || !!placing || !!review}>
        <button data-command="select" aria-pressed={tool === "select"} onClick={() => mode("select")}>Select</button>
        <button aria-pressed={tool === "route"} onClick={() => mode(tool === "route" ? "select" : "route")}>Route</button>
        <button disabled={routing || legends.length >= 1024} aria-pressed={tool === "text"}
          title={legends.length >= 1024 ? "The board already has 1,024 text items." : "Add silkscreen or assembly text"}
          onClick={addText}>Text…</button>
        <i />
        <button disabled={!routing && !view.canUndo} onClick={() => history("undo")}>Undo</button>
        <button disabled={routing || !view.canRedo} onClick={() => history("redo")}>Redo</button>
        <i />
        <button disabled={routing} title="Edit board rules and net widths (F4)" aria-keyshortcuts="F4" onClick={() => setEditing(true)}>Net Editor…</button>
        <button data-command="drc" disabled={routing} title="Check design rules (F7)" aria-keyshortcuts="F7" onClick={() => inspect(0)}>DRC…</button>
        <button disabled={routing || !view.canBackAnnotate} onClick={() => setAnnotating(true)}>Back-annotate…</button>
        <button disabled={routing || !unplaced} title="Place remaining components" onClick={() => void edit({ kind: "autoPlace" })}>Auto-place</button>
        <button disabled={routing || !!unplaced} title="Keep existing copper and preview routes for selected nets" onClick={() => setPlan("builtin")}>Auto-route</button>
        <button disabled={!!unavailable} title={unavailable || "Preview external Topola routes on the selected face"}
          onClick={() => setPlan("topola")}>Topola…</button>
        <button disabled={routing || !layout.tracks.length} onClick={() => void edit({ kind: "clearTracks" })}>Clear tracks</button>
        <span className="toolbar-spacer" />
        <button disabled={routing} title="Open PCB Viewer (F3)" aria-keyshortcuts="F3" onClick={() => setViewing(true)}>3D view…</button>
        <button disabled={routing} onClick={() => void send({ kind: "save" })}>Save</button>
        <button disabled={routing} onClick={() => void send({ kind: "saveAs" })}>Save as…</button>
        <button disabled={routing} title="Print board layers (Ctrl+P)" aria-keyshortcuts="Control+P" onClick={() => setPrinting(true)}>Print…</button>
        <button disabled={routing} className="primary" onClick={() => void send({ kind: "export" })}>Export KiCad…</button>
      </fieldset>
      <div className="pcb-main">
        <Canvas key={layout.width + "/" + layout.height} layout={layout} proposal={proposal} accepted={accepted}
          review={review} selected={proposal || review || placing || selectedText !== undefined ? undefined : selected}
          boardText={{ legends, visible, current: selectedText, select: selectText, edit: setEditingText, placing, enabled: tool === "select" && !proposal && !review }}
          track={track} tool={tool} net={net} draft={draft} endPad={endPad} layer={proposal?.layer ?? copper} busy={busy}
          onPad={onPad} onPart={select} onPoint={onPoint} onMove={place}
          onTrack={selectTrack} />
        {proposal ? <RoutePreview proposal={proposal} send={send} net={net} setNet={setNet}
          selected={accepted} change={setAccepted} requested={requested} />
          : review ? <DrcResults issues={diagnostics} review={review} select={inspect} finish={finishReview}
            unplaced={selected && !selected.at && review.issue?.targets.some(t => "reference" in t && t.reference === selected.reference) ? reference : undefined} />
          : placing ? <div className="pcb-inspector"><LegendPlacement draft={placing} edit={setEditingText} cancel={() => mode("select")} /></div>
          : <div className="pcb-inspector">
          {(!!legends.length || artwork) && tool === "select" && <LegendInspector legends={legends} visible={visible} current={selectedText}
            select={selectText} edit={setEditingText} move={placeText} remove={index => void edit({ kind: "removeLegend", index })}
            show={(layer, checked) =>
            {
              setVisible({ ...visible, [layer]: checked });
              if (!checked && selectedText !== undefined && legends[selectedText]?.layer === layer) { setSelectedText(undefined); }
            }} />}
          <section hidden={routing}>
            <h3>Board <span>mm</span></h3>
            <fieldset disabled={routing}>
              <Size key={layout.width + "/" + layout.height} layout={layout} resize={(width, height) => void edit({ kind: "resize", width, height })} />
              <small>{rules.layers} copper layer{rules.layers !== 1 && "s"} · {format(rules.grid)} mm grid</small>
              <button onClick={() => void send({ kind: "saveTemplate" })}>Save template…</button>
              <small>Includes size, routing defaults and classes. Net assignments stay in this project.</small>
            </fieldset>
          </section>
          <section hidden={routing}>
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
            {view.topolaAvailable && unavailable && !routing && <small>{unavailable}</small>}
            {tool === "route" ? <RouteControls key={copper + "/" + net + "/" + routing} layout={layout} layer={copper} net={net}
              draft={draft} onPad={onPad} onPoint={onPoint} onEnd={setEndPad} /> : !!layout.tracks.length &&
              <select aria-label="Select track" value={track ?? ""} onChange={event => selectTrack(event.target.value === "" ? -1 : Number(event.target.value))}>
                <option value="">Select track…</option>
                {layout.tracks.map((item, index) => (!net || net === item.net) &&
                  <option key={index} value={index}>{item.net} · {item.layer === "back" ? "Back" : "Front"} · #{index + 1} · {xy(item.points[0])} → {xy(item.points[item.points.length - 1])}</option>)}
              </select>}
            {selectedTrack && <small>Selected track · {selectedTrack.layer === "back" ? "Back" : "Front"} · {format(selectedTrack.width)} mm</small>}
            {track !== undefined && selectedTrack && <>
              <button onClick={() => setEditingTrack(true)}>Edit bends…</button>
              <button onClick={() => void edit({ kind: "removeTrack", index: track })}>Remove selected track</button>
            </>}
            {routing && <button onClick={() => mode("select")}>Cancel route</button>}
          </section>
          <section>
            <h3>Problems <span>{view.issues.length}</span></h3>
            {view.issues.length ? <ul>{view.issues.map((issue, index) => <li key={index}>
              {view.diagnostics?.[index] && !routing
                ? <button className="pcb-problem" title="Inspect this problem in DRC" onClick={() => inspect(index)}>{issue}</button>
                : issue}
            </li>)}</ul> : <small>No reported problems.</small>}
          </section>
        </div>}
      </div>
    </fieldset>
    {error && !modal && <p className="dialog-error" role="alert">{error}</p>}
    <footer><span role="status">{proposal ? "Review the proposed routes. Esc discards them."
      : review ? "Inspecting design rules · Esc returns to editing." : hint || instruction}</span>
      <span>{busy ? "Working…" : view.message}</span></footer>
  </div>
  {/* The print stylesheet isolates a direct child of the workbench from the dock. */}
  {printing && createPortal(<BoardPrint layout={layout} name={view.name} onClose={() => setPrinting(false)} />,
    ref.current?.closest(".workbench") ?? document.body)}
  {viewing && <BoardViewer layout={layout} name={view.name} onClose={() => setViewing(false)} />}
  {annotating && <BackAnnotation layout={layout} name={view.name} busy={busy} error={error} send={send} onClose={() => setAnnotating(false)} />}
  {editingText && <LegendDialog layout={layout} draft={editingText} busy={busy} error={error}
    onPlace={placeText} onSave={item => void edit({ kind: "legend", ...item })} onCancel={() => setEditingText(undefined)} />}
  {plan && <RoutingPlan layout={layout} engine={plan} initial={copper} highlighted={net} busy={busy} error={error}
    cancel={() => setPlan(undefined)} preview={(layer, names) => void propose(layer, names)} />}
  {editingTrack && track !== undefined && selectedTrack &&
    <TrackEditor layout={layout} index={track} busy={busy} error={error} send={send} onClose={() => setEditingTrack(false)} />}
  {editing && <NetEditor rules={rules} nets={nets} tracks={layout.tracks} busy={busy} error={error}
    cancel={() => setEditing(false)} apply={(rules, resize) => void edit({ kind: "rules", rules, resize })} />}</>;
}
