import { useMemo, type ComponentType } from "react";
import type { Snapshot } from "../types";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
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
    const prefs = useInstrumentPreferences(device, 1);
    return <div className="bench-window" data-device={device}>
      <InstrumentPanel name={name} model={model + " · Simulated"} label={"Simulated " + name}
        closeLabel={"Close " + name} onClose={onClose} focusRequest={focusRequest} dismissOnEscape collapsible>
        {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
          <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
          <Body sheet={sheet} prefs={prefs as Preferences<D>} />}
      </InstrumentPanel>
    </div>;
  };
}

export function useVoltagePorts(sheet: Snapshot, count: number)
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [leads, setLeads] = useLeads(() =>
    Array.from({ length: count }, () => ({ positive: "", reference: "ground" })));
  const channels = voltageChannels(nodes, leads);
  const port = (index: number, label: string, numbered = count > 1, reference = "Reference") => <div className="bench-pair">
    <InstrumentLeads nodes={nodes} probes={leads} selected={index} change={setLeads} label={label} numbered={numbered} reference={reference} />
  </div>;
  return { channels, port };
}
