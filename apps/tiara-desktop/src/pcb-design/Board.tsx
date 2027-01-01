import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { PcbEditor } from "../wasm.ts";
import { usePanelState } from "../docking/panelState";
import { createPortal } from "react-dom";
import { Canvas, type Tool } from "./Canvas";
import { BoardPrint } from "./BoardPrint";
import { BoardViewer } from "./BoardViewer";
import { BackAnnotation } from "./BackAnnotation";
import { DrcResults, type Review } from "./DrcResults";
import { allVisible, LegendDialog, LegendInspector, LegendPlacement, type TextDraft } from "./Legends";
import { Rsx } from "../instruments/Rsx";
import { padCenter } from "./geometry";
import { NetEditor } from "./NetEditor";
import { RoutePreview, RoutingPlan, topolaStatus } from "./RoutingPlan";
import { RouteControls } from "./RouteControls";
import { TrackEditor } from "./TrackEditor";
import { defaults, format, trackWidth } from "./rules";
import type { DesignProps, DrcIssue, Edit, Land, Layer, Layout, Package, Point } from "./types";

type BoardCommand = "select" | "route" | "text" | "undo" | "redo" | "rules" | "annotate" | "autoPlace"
  | "builtin" | "topola" | "clearTracks" | "viewer" | "save" | "saveAs" | "print" | "export" | "saveTemplate"
  | "place" | "rotate" | "unplace" | "editTrack" | "removeTrack"
  | { inspect: number } | { component: string } | { layer: Layer } | { net: string } | { track: number | null };

type Modal = "rules" | "annotate" | "builtin" | "topola" | "viewer" | "print" | "editTrack";
type SizeCommand = { width: string } | { height: string } | "resize";
type EditorState = {
  tool: Tool; reference?: string; net: string; layer: Layer; track?: number; draft: Point[]; endPad?: Point;
  placing?: TextDraft; hint: string; visible: typeof allVisible; selectedText?: number; reviewIndex?: number;
  accepted: string[]; requested: string[];
};
type EditorEvent = BoardCommand | "inspectDone" | { point: Point } | { moved: { reference: string; at: Point } }
  | { pad: Pick<Land, "kind" | "net" | "number"> & { reference: string; at: Point } }
  | { key: { key: string; primary: boolean; shift: boolean; alt: boolean; input: boolean; repeat: boolean } }
  | { committed: Edit } | { proposed: Pick<EditorState, "accepted" | "requested" | "layer"> }
  | { selectText: number | null } | { placeText: TextDraft } | { toggleLegend: { layer: string; checked: boolean } };
type EditorResponse = {
  state: EditorState; prevent: boolean;
  effect: "none" | "close" | "focus" | "dismiss" | "discard"
    | { modal: Modal } | { addText: TextDraft } | { edit: Edit } | { send: "save" | "saveAs" | "saveTemplate" | "export" } | { history: "undo" | "redo" };
};

function Size({ layout: { width, height }, resize }: { layout: Layout; resize: (width: number, height: number) => void })
{
  const [fields, update] = usePanelState<[string, string]>(`size.${width}/${height}`, [String(width), String(height)]);
  return <Rsx view="BoardDimensions" snapshot={{ width, height, fields }} send={(event: SizeCommand) => {
    if (event === "resize") { resize(Number(fields[0]), Number(fields[1])); }
    else if ("width" in event) { update(previous => [event.width, previous[1]]); }
    else { update(previous => [previous[0], event.height]); }
  }} />;
}

export function Board({ view, layout, send, close, busy, error, active }: DesignProps & { layout: Layout })
{
  const ref = useRef<HTMLDivElement>(null);
  const proposal = view.proposal;
  const [state, update] = usePanelState<EditorState>("board.editor", () => ({
    tool: "select", reference: layout.parts.find(part => !part.at)?.reference ?? layout.parts[0]?.reference,
    net: "", layer: "front", draft: [], hint: "", visible: allVisible, requested: [],
    accepted: proposal?.tracks.map(item => item.net) ?? [],
  }));
  const { placing, tool, reference, net, track, draft, endPad, hint, reviewIndex, visible, selectedText, requested, layer } = state;
  const accepted = useMemo(() => new Set(state.accepted), [state.accepted]);
  const [dialog, show] = useState<Modal | TextDraft>();
  const editingText = typeof dialog === "object" ? dialog : undefined;
  const plan = dialog === "builtin" || dialog === "topola" ? dialog : undefined;
  const dismiss = () => show(undefined);
  const diagnostics = useMemo<DrcIssue[]>(() => view.diagnostics ?? view.issues.map(message => ({ kind: "incomplete", message, targets: [] })), [view]);
  const review = useMemo<Review | undefined>(() => reviewIndex === undefined ? undefined : {
    index: reviewIndex, issue: diagnostics[reviewIndex],
  }, [reviewIndex, diagnostics]);
  const editor = useMemo(() => new PcbEditor(JSON.stringify({
    layout, diagnostics, canUndo: view.canUndo, canRedo: view.canRedo, proposal: !!proposal,
  })), [layout, diagnostics, view.canUndo, view.canRedo, proposal]);
  const legends = layout.legends ?? [];
  const artwork = layout.parts.some(part => part.graphics?.length);
  const rules = layout.rules ?? defaults;
  const copper = rules.layers > 1 ? layer : "front";
  const selectedTrack = track === undefined ? undefined : layout.tracks[track];
  const selected = layout.parts.find(part => part.reference === reference);
  const nets = useMemo(() => [...new Set(layout.parts.flatMap(part => part.pads.flatMap(pad => pad.net ? [pad.net] : [])))].sort(), [layout]);
  const routing = draft.length > 0;
  const modal = !!dialog;
  useLayoutEffect(() =>
  {
    if (active && !busy && !modal && (document.activeElement === document.body || document.activeElement?.matches(":disabled")))
    {
      ref.current?.focus({ preventScroll: true });
    }
  }, [active, busy, modal, view, placing]);
  const unavailable = topolaStatus(layout, copper, !!view.topolaAvailable, routing);
  function command(action: EditorEvent)
  {
    const { state: next, effect, prevent }: EditorResponse = JSON.parse(editor.dispatch(JSON.stringify({ state, action, busy, copper })));
    if (typeof action === "object" && "key" in action && effect === "none" && !prevent) { return false; }
    update(next);
    if (effect === "close") { close(); }
    else if (effect === "dismiss") { dismiss(); }
    else if (effect === "discard") { void send({ kind: "discardRoutes" }); }
    else if (effect === "focus") { requestAnimationFrame(() => {
      if (ref.current?.dataset.active === "true") { ref.current.querySelector<HTMLButtonElement>('[data-command="drc"]')?.focus(); }
    }); }
    else if (typeof effect === "object") {
      if ("modal" in effect) { show(effect.modal); }
      else if ("addText" in effect) { show(effect.addText); }
      else if ("edit" in effect) { void edit(effect.edit); }
      else if ("history" in effect) { void send({ kind: effect.history }).then(result => { if (result) { command("select"); } }); }
      else { void send({ kind: effect.send }); }
    }
    return prevent;
  }
  function keyboard(event: React.KeyboardEvent<HTMLDivElement>)
  {
    if (active && !modal && command({ key: {
      key: event.key, primary: event.ctrlKey || event.metaKey, shift: event.shiftKey, alt: event.altKey,
      input: event.target instanceof HTMLInputElement, repeat: event.repeat,
    } })) { event.preventDefault(); }
  }
  async function propose(side: Layer, names: string[])
  {
    if (!plan || proposal || busy) { return; }
    const result = await send({ kind: plan === "topola" ? "topola" : "previewRoutes", layer: side, nets: names });
    if (result?.proposal) { command({ proposed: {
      layer: result.proposal.layer, requested: names, accepted: result.proposal.tracks.map(item => item.net),
    } }); }
  }
  async function edit(change: Edit)
  {
    if (await send({ kind: "edit", edit: change })) { command({ committed: change }); }
  }
  const onPoint = (point: Point) => command({ point });
  const selectText = (index?: number) => command({ selectText: index ?? null });
  const placeText = (draft: TextDraft) => command({ placeText: draft });
  const onPad = (part: Package, pad: Land) => command({ pad: {
    reference: part.reference, at: padCenter(part, pad), kind: pad.kind, net: pad.net, number: pad.number,
  } });

  return <><div ref={ref} className="pcb-board" tabIndex={-1} data-active={active} onKeyDown={keyboard}>
    <Rsx view="PcbBoard" send={command} snapshot={{
      name: view.name, dirty: view.dirty, message: view.message, canUndo: view.canUndo, canRedo: view.canRedo,
      canBackAnnotate: !!view.canBackAnnotate, topolaAvailable: !!view.topolaAvailable, unavailable,
      busy, error: modal ? "" : error, proposal: !!proposal, review: !!review, placing: !!placing, routing, tool, hint,
      legends: legends.length, parts: layout.parts.map(({ reference, value, at }) => ({ reference, value, placed: !!at })),
      reference, selected: selected && { footprint: selected.footprint, fpl: selected.fpl, at: selected.at, rotation: selected.rotation },
      tracks: layout.tracks.map(({ net, layer, points }) => ({ net, layer, start: points[0], end: points[points.length - 1] })),
      track, width: selectedTrack && format(selectedTrack.width), copper, nets, net, layers: rules.layers, grid: format(rules.grid),
      trace: format(trackWidth(rules, net)), clearance: format(rules.clearance), issues: view.issues, diagnostics: view.diagnostics?.length ?? 0,
    }} slots={{
      canvas: <Canvas key={layout.width + "/" + layout.height} layout={layout} proposal={proposal} accepted={accepted}
          review={review} selected={proposal || review || placing || selectedText !== undefined ? undefined : selected}
          boardText={{ legends, visible, current: selectedText, select: selectText, edit: show, placing, enabled: tool === "select" && !proposal && !review }}
          track={track} tool={tool} net={net} draft={draft} endPad={endPad} layer={proposal?.layer ?? copper} busy={busy}
          onPad={onPad} onPart={part => command({ component: part.reference })} onPoint={onPoint} onMove={(part, at) => command({ moved: { reference: part.reference, at } })}
          onTrack={track => command({ track })} />,
      preview: proposal ? <RoutePreview proposal={proposal} send={send} net={net} setNet={net => update({ ...state, net })}
          selected={accepted} change={nets => update({ ...state, accepted: [...nets] })} requested={requested} />
          : review ? <DrcResults issues={diagnostics} review={review} select={inspect => command({ inspect })} finish={() => command("inspectDone")}
            unplaced={selected && !selected.at && review.issue?.targets.some(t => "reference" in t && t.reference === selected.reference) ? reference : undefined} />
          : placing ? <div className="pcb-inspector"><LegendPlacement draft={placing} edit={show} cancel={() => command("select")} /></div> : null,
      legends: (!!legends.length || artwork) && tool === "select" && <LegendInspector legends={legends} visible={visible} current={selectedText}
            select={selectText} edit={show} move={placeText} remove={index => void edit({ kind: "removeLegend", index })}
            show={(layer, checked) => command({ toggleLegend: { layer, checked } })} />,
      size: <Size key={layout.width + "/" + layout.height} layout={layout} resize={(width, height) => void edit({ kind: "resize", width, height })} />,
      route: tool === "route" && <RouteControls key={copper + "/" + net + "/" + routing} layout={layout} layer={copper} net={net}
              draft={draft} onPad={onPad} onPoint={onPoint} onEnd={endPad => update({ ...state, endPad })} />,
    }} />
  </div>
  {/* The print stylesheet isolates a direct child of the workbench from the dock. */}
  {dialog === "print" && createPortal(<BoardPrint layout={layout} name={view.name} onClose={dismiss} />,
    ref.current?.closest(".workbench") ?? document.body)}
  {dialog === "viewer" && <BoardViewer layout={layout} name={view.name} onClose={dismiss} />}
  {dialog === "annotate" && <BackAnnotation layout={layout} name={view.name} busy={busy} error={error} send={send} onClose={dismiss} />}
  {editingText && <LegendDialog layout={layout} draft={editingText} busy={busy} error={error}
    onPlace={placeText} onSave={item => void edit({ kind: "legend", ...item })} onCancel={dismiss} />}
  {plan && <RoutingPlan layout={layout} engine={plan} initial={copper} highlighted={net} busy={busy} error={error}
    cancel={dismiss} preview={(layer, names) => void propose(layer, names)} />}
  {dialog === "editTrack" && track !== undefined && selectedTrack &&
    <TrackEditor layout={layout} index={track} busy={busy} error={error} send={send} onClose={dismiss} />}
  {dialog === "rules" && <NetEditor rules={rules} nets={nets} tracks={layout.tracks} busy={busy} error={error}
    cancel={dismiss} apply={(rules, resize) => void edit({ kind: "rules", rules, resize })} />}</>;
}
