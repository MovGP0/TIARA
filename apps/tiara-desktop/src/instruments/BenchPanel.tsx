import { useMemo, type ComponentType } from "react";
import type { Snapshot } from "../types";
import { InstrumentWindow } from "./controls/InstrumentPanel";
import type { BenchDevice } from "./benchTypes";
import type { Preferences } from "./useBench";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import "./bench-panel.css";

export interface PanelProps<D extends BenchDevice>
{
  sheet: Snapshot;
  prefs: Preferences<D>;
}

export function benchPanel<D extends BenchDevice>(device: D, name: string, model: string, Body: ComponentType<PanelProps<D>>)
{
  return function BenchPanel({ sheet, focusRequest, onClose }: {
    sheet: Snapshot; focusRequest: object; onClose: () => void;
  })
  {
    return <InstrumentWindow frame="bench-window" device={device} name={name} model={model} focusRequest={focusRequest} onClose={onClose}>
      {prefs => <Body sheet={sheet} prefs={prefs as Preferences<D>} />}
    </InstrumentWindow>;
  };
}

export function useVoltagePorts(sheet: Snapshot, count: number)
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [leads, setLeads] = useLeads(() =>
    Array.from({ length: count }, () => ({ positive: "", reference: "ground" })));
  const channels = voltageChannels(nodes, leads);
  const port = (index: number, label: string, numbered = count > 1, reference = "Reference") =>
    <InstrumentLeads pair nodes={nodes} probes={leads} selected={index} change={setLeads} label={label} numbered={numbered} reference={reference} />;
  return { channels, port };
}
