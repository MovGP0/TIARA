import { usePanelState } from "../docking/panelState";
import { Rsx } from "../instruments/Rsx";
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
  const scope = `route.${layer}.${net}.${draft.length ? "end" : "start"}`;
  const [fields, persist] = usePanelState<Fields>(scope);
  function command(action: RouteCommand)
  {
    if ("fields" in action) { persist(action.fields); }
    else if ("point" in action) { onPoint(action.point); }
    else if ("end" in action) { onEnd(action.end ?? undefined); }
    else
    {
      const part = layout.parts[action.pad[0]];
      onPad(part, part.pads[action.pad[1]]);
    }
  }
  return <Rsx key={scope} view="RouteControls" send={command} snapshot={{ layout, layer, net, draft, fields }} />;
}

type Fields = { id: string; x: string; y: string };
type RouteCommand = { fields: Fields } | { point: Point } | { end: Point | null } | { pad: [number, number] };
