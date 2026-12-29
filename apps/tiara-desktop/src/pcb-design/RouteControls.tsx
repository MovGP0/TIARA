import { useState } from "react";
import { padCenter, xy } from "./geometry";
import type { Land, Layer, Layout, Package, Point } from "./types";

interface Props
{
  layout: Layout;
  layer: Layer;
  net: string;
  draft: Point[];
  onPad: (part: Package, pad: Land) => void;
  onPoint: (point: Point) => void;
  onEnd: (at?: Point) => void;
}

export function RouteControls({ layout, layer, net, draft, onPad, onPoint, onEnd }: Props)
{
  const [id, setId] = useState("");
  const start = draft[0];
  const last = draft.at(-1);
  const options = layout.parts.flatMap((part, i) => !part.at ? [] : part.pads.flatMap((pad, j) =>
  {
    if (!pad.net || (net && pad.net !== net) || pad.kind === "np_thru_hole"
      || (layer === "back" && pad.kind !== "thru_hole")) { return []; }
    const at = padCenter(part, pad);
    if (start && start[0] === at[0] && start[1] === at[1]) { return []; }
    return [{ part, pad, at, key: i + "/" + j }];
  }));
  const selected = options.find(item => item.key === id);
  return <div className="pcb-manual-route">
    {last && <form onSubmit={event =>
    {
      event.preventDefault();
      const form = event.currentTarget;
      const fields = new FormData(form);
      onPoint([Number(fields.get("x")), Number(fields.get("y"))]);
      form.reset();
      form.querySelector("input")?.focus();
    }}>
      <small>Last point · {xy(last)}</small>
      <div className="pcb-size">
        <label>Bend X (mm)<input type="number" step="any" name="x" min="0" max={layout.width} required /></label>
        <label>Bend Y (mm)<input type="number" step="any" name="y" min="0" max={layout.height} required /></label>
      </div>
      <button type="submit">Add bend</button>
    </form>}
    <select aria-label={start ? "End pad" : "Start pad"} value={selected?.key ?? ""} onChange={event =>
    {
      setId(event.target.value);
      if (start) { onEnd(options.find(item => item.key === event.target.value)?.at); }
    }}>
      <option value="">{start ? "Choose end pad" : "Choose start pad"}</option>
      {options.map(({ part, pad, at, key }) => <option key={key} value={key}>
        {part.reference}.{pad.number} · {pad.net} · {xy(at)}
      </option>)}
    </select>
    <button disabled={!selected} onClick={() =>
    {
      if (selected) { onPad(selected.part, selected.pad); }
    }}>{start ? "Finish track" : "Start track"}</button>
    {!options.length && <small>No eligible pad on this face{net && " for " + net}.</small>}
  </div>;
}
