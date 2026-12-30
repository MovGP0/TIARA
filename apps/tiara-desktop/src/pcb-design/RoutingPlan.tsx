import { useMemo, useState } from "react";
import { usePanelState } from "../docking/panelState";
import { Dialog } from "../shared/Dialog";
import { format } from "./rules";
import type { Layer, Layout, Proposal, Send } from "./types";
import "./routing-plan.css";

export function topolaStatus(layout: Layout, layer: Layer, installed: boolean, routing: boolean)
{
  if (!installed) { return "To enable Topola, set TIARA_TOPOLA to the full path of a trusted Topola CLI executable and restart TIARA."; }
  if (routing) { return "Finish or cancel the current track before using Topola."; }
  if (layout.parts.some(part => !part.at)) { return "Place every component before using Topola."; }
  if (layout.parts.reduce((sum, part) => sum + part.pads.length, 0) > 1024) { return "Topola supports up to 1,024 pads."; }
  if (layout.tracks.some(track => (track.layer ?? "front") === layer))
  {
    return "Topola needs an empty routing face. Auto-route can extend existing tracks.";
  }
  return "";
}

function engineName(engine: Proposal["engine"])
{
  return engine === "topola" ? "Topola" : "Auto-route";
}

function NetPicker({ scope, names, selected, change, suffix }: {
  scope: "plan" | "preview";
  names: string[]; selected: Set<string>; change: (nets: Set<string>) => void;
  suffix?: (name: string) => string;
})
{
  const [filter, setFilter] = usePanelState(scope + ".filter", "");
  const [limit, setLimit] = usePanelState(scope + ".limit", 50);
  const filtered = filter ? names.filter(net => net.toLowerCase().includes(filter.toLowerCase())) : names;
  return <div className="pcb-net-picker">
    <div className="pcb-row">
      <strong>{selected.size} of {names.length}</strong>
      <button type="button" disabled={selected.size === names.length} onClick={() => change(new Set(names))}>Select all</button>
      <button type="button" disabled={!selected.size} onClick={() => change(new Set())}>Clear</button>
    </div>
    {names.length > 8 && <input type="search" aria-label="Filter nets" placeholder="Filter nets" value={filter}
      onChange={event => { setFilter(event.target.value); setLimit(50); }}
      onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />}
    <div className="pcb-net-list">
      {filtered.slice(0, limit).map(net => <label key={net}>
        <input type="checkbox" aria-label={net} checked={selected.has(net)} onChange={event =>
        {
          const updated = new Set(selected);
          if (event.target.checked) { updated.add(net); } else { updated.delete(net); }
          change(updated);
        }} />
        {net}
        {suffix && <span>{suffix(net)}</span>}
      </label>)}
      {!filtered.length && <small>No matching nets.</small>}
      {filtered.length > limit && <button type="button" onClick={() => setLimit(limit + 50)}>Show more</button>}
    </div>
  </div>;
}

interface PlanProps
{
  engine: Proposal["engine"];
  layout: Layout;
  initial: Layer;
  highlighted: string;
  busy: boolean;
  error: string;
  cancel: () => void;
  preview: (layer: Layer, nets: string[]) => void;
}

export function RoutingPlan({ engine, layout, initial, highlighted, busy, error, cancel, preview }: PlanProps)
{
  const [layer, setLayer] = useState(initial);
  const external = engine === "topola";
  const issue = external && topolaStatus(layout, layer, true, false);
  const eligible = useMemo(() =>
  {
    const counts = new Map<string, number>();
    for (const part of layout.parts)
    {
      for (const pad of part.pads)
      {
        if (pad.net && (layer === "front" || pad.kind === "thru_hole"))
        {
          counts.set(pad.net, (counts.get(pad.net) ?? 0) + 1);
        }
      }
    }
    return [...counts.keys()].filter(net => counts.get(net)! >= 2).sort();
  }, [layout, layer]);
  const [selection, setSelection] = useState<Set<string>>();
  const selected = new Set(eligible.filter(name => selection ? selection.has(name) : !highlighted || highlighted === name));
  const [requested, setRequested] = useState(false);

  return <Dialog title={engineName(engine) + " · Route nets"} className="pcb-route-plan" busy={busy}
    error={issue || (requested ? error : "")} onCancel={cancel} submitLabel="Preview routes" showHelp={false}
    helpAvailable={false} submitDisabled={!!issue || !selected.size}
    onKeyDown={event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); } }}
    onSubmit={() => { setRequested(true); preview(layer, [...selected]); }}>
    <label className="pcb-row">Routing layer
      <select value={layer} onChange={event => { setLayer(event.target.value as Layer); setRequested(false); }}>
        <option value="front">Front copper</option>
        {(layout.rules?.layers ?? 1) > 1 && <option value="back">Back copper</option>}
      </select>
    </label>
    <p>{external ? "Topola routes on an empty face. Existing tracks on the other face stay in place."
      : "The built-in router keeps existing tracks and attempts the remaining connections."}</p>
    <h3>Choose nets</h3>
    <small>{layer === "back" ? "Only nets with at least two plated through-hole pads are shown."
      : "Only nets with at least two pads on this face are shown."}</small>
    <NetPicker scope="plan" names={eligible} selected={selected} change={nets => { setSelection(nets); setRequested(false); }} />
    <p role="status">{busy && external ? "Running Topola. This may take up to 30 seconds."
      : "Review the proposed tracks before making changes."}</p>
  </Dialog>;
}

export function RoutePreview({ proposal, send, selected, change, requested, net, setNet }: {
  proposal: Proposal; send: Send; selected: Set<string>; change: (nets: Set<string>) => void;
  requested: string[]; net: string; setNet: (value: string) => void;
})
{
  const { tracks, layer, length, nets, issues } = proposal;
  const counts = new Map<string, number>();
  let total = 0, added = 0;
  for (const track of tracks)
  {
    counts.set(track.net, (counts.get(track.net) ?? 0) + 1);
    if (!selected.has(track.net)) { continue; }
    total++;
    for (let i = 1; i < track.points.length; i++)
    {
      const [x, y] = track.points[i], [a, b] = track.points[i - 1];
      added += Math.hypot(x - a, y - b);
    }
  }
  const names = [...counts.keys()].sort();
  const skipped = requested.filter(name => !counts.has(name));
  const full = selected.size === nets;
  const title = engineName(proposal.engine) + " preview";
  return <div className="pcb-inspector pcb-route-preview" role="region" aria-label={title}>
    <section>
      <h3>{title} <span>{layer === "front" ? "Front" : "Back"} copper</span></h3>
      <small>Checked nets appear in cyan. Apply adds their tracks in one undo step.</small>
      <dl>
        <dt>New tracks</dt><dd>{total}</dd>
        <dt>Routed nets</dt><dd>{selected.size}</dd>
        <dt>Added length</dt><dd>{(full ? length : added).toFixed(3)} mm</dd>
      </dl>
      <select aria-label="Highlight proposed net" value={net} onChange={event => setNet(event.target.value)}>
        <option value="">All proposed nets</option>
        {names.filter(name => selected.has(name)).map(name => <option key={name}>{name}</option>)}
      </select>
      <NetPicker scope="preview" names={names} selected={selected} change={nets =>
      {
        if (!nets.has(net)) { setNet(""); }
        change(nets);
      }} suffix={name => format(counts.get(name)!) + (counts.get(name) === 1 ? " track" : " tracks")} />
      <div className="pcb-row">
        <button onClick={() => void send({ kind: "discardRoutes" })}>Discard</button>
        <button className="primary" disabled={!selected.size} onClick={() =>
          void send({ kind: "acceptRoutes", nets: names.filter(name => selected.has(name)) })}>Apply</button>
      </div>
      {!!skipped.length && <small>No new tracks for {skipped.join(", ")}.</small>}
    </section>
    <section>
      <h3>Problems for full proposal <span>{issues.length}</span></h3>
      {!full && <small>TIARA will recheck the selected subset when you apply it.</small>}
      {issues.length ? <ul>{issues.map((issue, index) => <li key={index}>{issue}</li>)}</ul> : <small>No reported problems.</small>}
    </section>
  </div>;
}
