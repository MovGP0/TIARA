import { memo, useId, useLayoutEffect, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { defaults, format } from "./rules";
import { Dialog } from "../shared/Dialog";
import { Pad } from "./Canvas";
import type { Layout, Point, Send } from "./types";
import "./track-editor.css";

interface Props
{
  layout: Layout;
  index: number;
  send: Send;
  busy: boolean;
  error: string;
  onClose: () => void;
}

// Keep fixed copper separate so dragging a bend doesn't regenerate every footprint.
const Surroundings = memo(function Surroundings({ layout, index }: Pick<Props, "layout" | "index">)
{
  const track = layout.tracks[index], layer = track.layer ?? "front";
  const copper = useRef<SVGGElement>(null);
  useLayoutEffect(() =>
  {
    const svg = copper.current?.ownerSVGElement;
    if (!svg) { return; }
    const focus = () => svg.focus({ preventScroll: true });
    focus();
    svg.addEventListener("pointerdown", focus);
    return () => svg.removeEventListener("pointerdown", focus);
  }, []);
  return <g ref={copper} pointerEvents="none">
    {layout.tracks.map((other, i) => i !== index && <polyline key={i} points={other.points.join(" ")}
      opacity={(other.layer ?? "front") === layer ? 0.85 : 0.24} stroke={other.layer === "back" ? "#70baff" : "#ee8560"}
      fill="none" strokeWidth={other.width} strokeLinejoin="round" strokeLinecap="round" />)}
    {layout.parts.map(part => part.at && <g key={part.reference} transform={"translate(" + part.at.join(" ") + ")"}>
      {part.pads.map((pad, i) => <Pad key={i} part={part} pad={pad} layer={layer} highlight={track.net === pad.net} onPad={() => {}} />)}
    </g>)}
  </g>;
});

type EditorStatus = { disabled: boolean; resetDisabled: boolean; error: string };
type EditorCommand = { status: EditorStatus } | { apply: Point[] };

export function TrackEditor(props: Props)
{
  const { index, layout } = props;
  const track = layout.tracks[index];
  return <Editor key={JSON.stringify([index, track.net, track.layer, track.points])} {...props} />;
}

function Editor({ layout, index, busy, error, send, onClose }: Props)
{
  const track = layout.tracks[index];
  const rules = layout.rules ?? defaults;
  const id = useId();
  const [status, setStatus] = useState<EditorStatus>({ disabled: true, resetDisabled: true, error: "" });
  const [request, setRequest] = useState({ sequence: 0, reset: false });
  function dispatch(reset: boolean)
  {
    setRequest(previous => ({ sequence: previous.sequence + 1, reset }));
  }
  function command(action: EditorCommand)
  {
    if ("status" in action) { setStatus(action.status); }
    else if (!busy)
    {
      void send({ kind: "edit", edit: { kind: "reshape", index, points: action.apply } })
        .then(result => { if (result) { onClose(); } });
    }
  }

  return <Dialog title="Edit track bends" className="pcb-track-editor" busy={busy} onSubmit={() => dispatch(false)} onCancel={onClose}
    submitDisabled={status.disabled} submitLabel="Apply bends" showHelp={false} helpAvailable={false}
    error={status.error} initialFocus="svg"
    actions={<button type="button" disabled={busy || status.resetDisabled} onClick={() => dispatch(true)}>Reset</button>}
    onKeyDown={event =>
    {
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); }
    }}>
    <Rsx view="TrackEditor" send={command} snapshot={{
      id, track, busy, error, request, width: layout.width, height: layout.height, grid: rules.grid,
      gridLabel: format(rules.grid), widthLabel: format(track.width), marginLabel: format(rules.clearance + track.width / 2),
      clearance: rules.clearance,
    }} slots={{ surroundings: <Surroundings layout={layout} index={index} /> }} />
  </Dialog>;
}
