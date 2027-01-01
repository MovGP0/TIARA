import { Rsx } from "./Rsx";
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
import { dispatchLog, logSnapshot, type LogCommand, UnitProvider, useDeviceBank } from "./DeviceContext";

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
  type RackCommand = { Open: number } | { Log: [string, LogCommand] };
  const rows = logs.flatMap(entry => {
    const part = sheet.parts.find(p => p.id === entry.id && p.kind === entry.kind);
    return part ? [{ key: entry.device + "/" + entry.id, part, entry }] : [];
  });
  return <Rsx view="InstrumentRack" snapshot={{
    picked: picked && device ? { id: picked.id, name: picked.label,
      model: benchPalette.find(entry => entry.kind === picked.kind)?.name ?? picked.kind,
      pins: sheet.instrumentTerminals?.[picked.id] } : null,
    logs: rows.map(({ key, part, entry }) => ({ key, id: entry.id, log: logSnapshot(entry, part.label),
      status: entry.scopeStatus || null, error: entry.view.state === "error" ? entry.view.message : null,
      show: !!probeDevice(part) && part !== picked })),
  }} send={(c: RackCommand) => {
    if ("Open" in c) {
      const part = sheet.parts.find(p => p.id === c.Open);
      if (part) open({ owner, kind: part.kind, id: part.id });
    } else {
      const row = rows.find(row => row.key === c.Log[0]);
      if (row) dispatchLog(row.entry, row.part.label, c.Log[1]);
    }
  }} />;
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
