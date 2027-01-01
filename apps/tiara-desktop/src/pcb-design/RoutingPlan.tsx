import { useState } from "react";
import { usePanelState } from "../docking/panelState";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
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

type Picker = { filter: string; limit: number };
type PlanCommand = { layer: Layer; nets: string[]; issue: string };
type PreviewCommand = { highlight: string } | { selection: string[] } | { kind: "acceptRoutes"; nets: string[] } | { kind: "discardRoutes" };

export function RoutingPlan({ engine, layout, initial, highlighted, busy, error, cancel, preview }: PlanProps)
{
  const [picker, persist] = usePanelState<Picker>("plan.picker");
  const [plan, setPlan] = useState<PlanCommand>();
  const [requested, setRequested] = useState(false);
  function command(action: PlanCommand | { picker: Picker })
  {
    if ("picker" in action) { persist(action.picker); }
    else { setPlan(action); setRequested(false); }
  }
  const issues = engine === "topola" ? {
    front: topolaStatus(layout, "front", true, false), back: topolaStatus(layout, "back", true, false),
  } : undefined;
  return <Dialog title={(engine === "topola" ? "Topola" : "Auto-route") + " · Route nets"} className="pcb-route-plan" busy={busy}
    error={plan?.issue || (requested ? error : "")} onCancel={cancel} submitLabel="Preview routes" showHelp={false}
    helpAvailable={false} submitDisabled={!!plan?.issue || !plan?.nets.length}
    onKeyDown={event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); } }}
    onSubmit={() => { if (plan) { setRequested(true); preview(plan.layer, plan.nets); } }}>
    <Rsx view="RoutingPlan" send={command} snapshot={{
      initial, highlighted, busy, picker, issues, layers: layout.rules?.layers ?? 1,
      pads: layout.parts.flatMap(part => part.pads.map(({ net, kind }) => ({ net, kind }))),
    }} />
  </Dialog>;
}

export function RoutePreview({ proposal, send, selected, change, requested, net, setNet }: {
  proposal: Proposal; send: Send; selected: Set<string>; change: (nets: Set<string>) => void;
  requested: string[]; net: string; setNet: (value: string) => void;
})
{
  const [picker, persist] = usePanelState<Picker>("preview.picker");
  function command(action: PreviewCommand | { picker: Picker })
  {
    if ("picker" in action) { persist(action.picker); }
    else if ("highlight" in action) { setNet(action.highlight); }
    else if ("selection" in action) { change(new Set(action.selection)); }
    else { void send(action); }
  }
  return <Rsx view="RoutePreview" send={command} snapshot={{ proposal, selected: [...selected], requested, net, picker }} />;
}
