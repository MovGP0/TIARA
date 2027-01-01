import { useId } from "react";
import { Rsx } from "../instruments/Rsx";
import { SourceCode } from "../shared/SourceCode";
import { bands, download, type FilterPreview, type FilterSpec } from "./settings";

type PlotSettings = Pick<FilterSpec, "startHz" | "stopHz" | "passDb" | "passDb2" | "stopDb" | "stopDb2">;

function plotSettings({ startHz, stopHz, passDb, passDb2, stopDb, stopDb2 }: PlotSettings)
{
  return { startHz, stopHz, passDb, passDb2, stopDb, stopDb2 };
}

export function Magnitude({ spec, preview }: { spec: PlotSettings; preview: Pick<FilterPreview, "points" | "edges"> })
{
  const clip = useId();
  return <Rsx view="FilterMagnitude" snapshot={{ clip, spec: plotSettings(spec), preview }} />;
}

interface ResponseProps
{
  spec: FilterSpec;
  preview: FilterPreview;
  onExport: () => void;
  exporting: boolean;
  disabled: boolean;
}

type ResponseCommand = "export" | "download";

export function Response({ spec, preview, onExport, exporting, disabled }: ResponseProps)
{
  const clip = useId();
  const { netlist, ...response } = preview;
  const settings = { ...plotSettings(spec), selectivity: spec.selectivity, resistance: spec.resistance, edges: spec.edges };
  return <Rsx view="FilterResponse"
    snapshot={{ clip, spec: settings, preview: response, labels: bands[spec.selectivity].labels, exporting, disabled }}
    send={(command: ResponseCommand) => {
      if (command === "export") { onExport(); }
      else { download("filter.cir", netlist, "text/plain"); }
    }}
    slots={{
      netlist: <SourceCode tabIndex={0} aria-label="Filter netlist" language="spice" style={{ margin: 0 }}>{netlist}</SourceCode>,
    }} />;
}
