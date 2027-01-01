import { useSyncExternalStore } from "react";
import type { Snapshot, Part } from "../types";
import { instrumentDevice, benchPalette } from "../instrumentSymbols";
import { Oscilloscope } from "./Oscilloscope";
import { FunctionGenerator } from "./FunctionGenerator";
import { Multimeters } from "./multimeter/Multimeters";
import { PowerPanel } from "./PowerPanel";
import { DigitalPanel } from "./DigitalPanel";
import { RFPanel } from "./RFPanel";
import { XYPanel } from "./XYPanel";
import { SignalPanel } from "./SignalPanel";
import { NetworkPanel } from "./NetworkPanel";
import { SpectrumPanel } from "./SpectrumPanel";
import { LogControls, UnitProvider, useDeviceBank } from "./DeviceContext";

export type Request = { owner: string; id: number; kind: string };

export function probeDevice(part?: Part)
{
  if (!part || part.hidden || part.catalogue || part.registry) { return undefined; }
  const device = instrumentDevice(part.kind);
  return device === "voltmeter" || device === "ammeter" || device === "impedance" || device === "lcr"
    ? undefined : device;
}

/** Keep panel opening explicit so placing an instrument never covers the wiring canvas. */
export function InstrumentRack({ sheet, open }: {
  sheet: Snapshot; open: (request: Request) => void;
})
{
  const bank = useDeviceBank()!;
  useSyncExternalStore(bank.subscribe, bank.snapshot);
  const picked = sheet.selected.length === 1 ? sheet.parts.find(p => p.id === sheet.selected[0]) : undefined;
  const device = probeDevice(picked);
  const logs = bank.recordings();
  const owner = sheet.interactiveOwner;
  if (!owner || (!device && !logs.length)) { return null; }
  const panel = (part: Part) => open({ owner, kind: part.kind, id: part.id });
  const pins = picked && sheet.instrumentTerminals?.[picked.id];
  return <section className="vi-rack" aria-label="Schematic instruments">
    {picked && device && <>
      <button type="button" onClick={() => panel(picked)}>
        Open {picked.label} · {benchPalette.find(entry => entry.kind === picked.kind)?.name ?? picked.kind}
      </button>
      {pins && <small>{pins.filter(Boolean).length}/{pins.length} pins connected</small>}
    </>}
    {logs.map(entry =>
    {
      const part = sheet.parts.find(p => p.id === entry.id && p.kind === entry.kind);
      if (!part) { return null; }
      return <div key={entry.device + entry.id}>
        <strong>{part.label} · {entry.recording ? "Logging" : entry.scopeStatus || "Recorded"}</strong>
        {entry.view.state === "error" && <small role="alert">{entry.view.message}</small>}
        {probeDevice(part) && part !== picked && <button type="button" onClick={() => panel(part)}>Show {part.label}</button>}
        <LogControls bank={bank} runtime={entry} name={part.label} />
      </div>;
    })}
  </section>;
}

export function BenchInstrument({ sheet, request, close, add }: {
  sheet: Snapshot; request: { device: NonNullable<ReturnType<typeof probeDevice>>; id?: number; slot: number };
  close: () => void; add?: () => void;
})
{
  const part = sheet.parts.find(p => p.id === request.id);
  const { device } = request;
  const props = { sheet, focusRequest: request, onClose: close };
  function render()
  {
    switch (device)
    {
      case "oscilloscope": return <Oscilloscope {...props} />;
      case "generator": return <FunctionGenerator {...props} />;
      case "multimeter": return <Multimeters {...props} slot={request.slot} add={add} />;
      case "supply": case "load": return <PowerPanel {...props} device={device} />;
      case "pattern": case "analyzer": return <DigitalPanel {...props} device={device} />;
      case "rf": return <RFPanel {...props} />;
      case "xy": return <XYPanel {...props} />;
      case "spectrum": return <SpectrumPanel {...props} />;
      case "signal": return <SignalPanel {...props} />;
      case "network": return <NetworkPanel {...props} />;
    }
  }
  return !part ? render() : <UnitProvider key={part.id} sheet={sheet} part={part} device={device}>{render()}</UnitProvider>;
}
