import { useState } from "react";
import { bounds, type Correction, type Network, type NetworkSettings, type NetworkControl, type Search, type Segment, type Standard } from "./networkTypes";
import { Rsx } from "./Rsx";
import { Dial } from "./controls/Dial";

interface Props {
  settings: NetworkSettings;
  change: (fields: Partial<NetworkSettings>) => Promise<void>;
  send: (action: NetworkControl) => Promise<void>;
  panel?: Network;
}

export function SegmentTable({ settings, change }: Props)
{
  const { startHz, stopHz, points } = settings;
  type BandCommand = { segments: Segment[] };
  return <Rsx view="NetworkBands" snapshot={{ startHz, stopHz, points, enabled: true, segments: settings.segments }}
    send={(c: BandCommand) => change(c)} />;
}

export function MarkerControls({ panel, settings, change, send }: Props)
{
  const { startHz, stopHz, points } = bounds(settings);
  const [marker, select] = useState(0);
  const selected = panel?.markers?.[marker];
  const fixed = typeof selected === "object" && "fixed" in selected;
  const tracking = typeof selected === "object" && "tracking" in selected;
  type MarkerCommand = { Select: string } | { Reference: number | null } | { Fix: boolean } | { Find: Search };
  return <Rsx view="NetworkMarkers" snapshot={{ marker: String(marker), reference: String(settings.referenceMarker ?? ""),
    mode: fixed ? "fixed" : tracking ? "tracking" : "normal", available: !!panel?.trace?.markers[marker], trace: !!panel?.trace, start: startHz, stop: stopHz }}
    send={(c: MarkerCommand) => {
      if ("Select" in c) return select(Number(c.Select));
      if ("Reference" in c) return change({ referenceMarker: c.Reference });
      if ("Fix" in c) return send({ fixMarker: { marker, fixed: c.Fix } });
      return send({ searchMarker: { marker, search: c.Find } });
    }} slots={{ dial: <Dial label={"Marker " + (marker + 1)} key={marker} unit="Hz" min={0} max={4.5e9}
      coarse={(stopHz - startHz) / 10} fine={(stopHz - startHz) / points} value={settings.markersHz[marker]}
      onChange={hz => change({ markersHz: marker === 0 ? [hz, settings.markersHz[1]] : [settings.markersHz[0], hz] })} /> }} />;
}

export function CalibrationControls({ panel, settings, change, send }: Props)
{
  type CalibrationCommand = "Fixture" | { Collect: [number, Standard] } | { Apply: Correction | null };
  return <Rsx view="NetworkCalibration" snapshot={{ fixture: !!settings.fixture, parameter: settings.parameter,
    active: panel?.calibration?.active, standards: panel?.calibration?.standards ?? [[], []] }}
    send={(c: CalibrationCommand) => {
      if (c === "Fixture") return change({ fixture: !settings.fixture });
      if ("Apply" in c) return send({ apply: c.Apply });
      const [port, standard] = c.Collect;
      return send({ collect: { port, standard } });
    }} />;
}

export type MemoryView = "data" | "memory" | "both";
export function TraceControls({ panel, send, view, setView }: Props & { view: MemoryView; setView: (view: MemoryView) => void })
{
  const { extensions, memory, math } = panel?.processing ?? {
    extensions: [{ enabled: false, delaySeconds: 0, lossDb: 0 }, { enabled: false, delaySeconds: 0, lossDb: 0 }],
    memory: null, math: "off",
  };
  type TraceCommand = "Store" | { Show: MemoryView } | { Math: import("./networkTypes").TraceMath }
    | { Enable: [number, boolean] } | { Delay: [number, number] } | { Loss: [number, number] };
  return <Rsx view="NetworkTraceControls" snapshot={{ store: !!panel?.trace && math === "off", memory: !!memory,
    view: memory ? view : "data", math, extensions: extensions.map(port => ({ enabled: port.enabled,
      delay: Number((port.delaySeconds * 1e9).toPrecision(12)), loss: port.lossDb })) }}
    send={(c: TraceCommand) => {
      if (c === "Store") return send("storeMemory");
      if ("Show" in c) return setView(c.Show);
      if ("Math" in c) return send({ traceMath: c.Math });
      const [i] = "Enable" in c ? c.Enable : "Delay" in c ? c.Delay : c.Loss;
      const patch = "Enable" in c ? { enabled: c.Enable[1] } : "Delay" in c ? { delaySeconds: c.Delay[1] * 1e-9 } : { lossDb: c.Loss[1] };
      const port = { ...extensions[i], ...patch };
      return send({ extensions: i ? [extensions[0], port] : [port, extensions[1]] });
    }} />;
}
