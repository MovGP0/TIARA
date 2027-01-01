import { instrument_probe, instrument_rack } from "../wasm.ts";
import type { Device } from "./preferenceTypes";
import type { QuickDevice } from "./QuickMeters";
import type { DeviceRuntime } from "./deviceRuntime";
import { Rsx } from "./Rsx";
import { useSyncExternalStore } from "react";
import type { Snapshot, Part } from "../types";
import { instrumentDevices, benchPalette } from "../instrumentSymbols";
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

type BenchDevice = Exclude<Device, QuickDevice>;
type RackResponse = {
  snapshot: object;
  open: Map<number, Request>;
  rows: Map<string, { entry: DeviceRuntime; name: string }>;
};

export function probeDevice(part?: Part): BenchDevice | undefined
{
  return instrument_probe(part, instrumentDevices);
}

/** Keep panel opening explicit so placing an instrument never covers the wiring canvas. */
export function InstrumentRack({ sheet, open }: {
  sheet: Snapshot; open: (request: Request) => void;
})
{
  const bank = useDeviceBank()!;
  useSyncExternalStore(bank.subscribe, bank.snapshot);
  const rack: RackResponse | undefined = instrument_rack(sheet, bank.recordings(), instrumentDevices, benchPalette, logSnapshot);
  if (!rack) return null;
  type RackCommand = { Open: number } | { Log: [string, LogCommand] };
  return <Rsx view="InstrumentRack" snapshot={rack.snapshot} send={(command: RackCommand) => {
    if ("Open" in command) {
      const request = rack.open.get(command.Open);
      if (request) open(request);
    } else {
      const row = rack.rows.get(command.Log[0]);
      if (row) dispatchLog(row.entry, row.name, command.Log[1]);
    }
  }} />;
}

export function BenchInstrument({ sheet, request, close, add }: {
  sheet: Snapshot; request: { device: BenchDevice; id?: number; slot: number };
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
