import { useMemo, useReducer, useState } from "react";
import { LogicPatches } from "../wasm.ts";
import type { Snapshot } from "../types";
import { Rsx } from "./Rsx";
import { connections } from "./InstrumentLeads";
import { useUnit } from "./DeviceContext";
import type { Channel, Terminal } from "./types";

export const logicMode = { type: "digital", endSeconds: 1e-6, ideal: true } as const;

export function useLogicProbes(sheet: Snapshot, voltage = false, clocks = false) {
  const nodes = useMemo(() => [...connections(sheet).values()], [sheet]);
  const [patches] = useState(() => new LogicPatches(clocks));
  const [, refresh] = useReducer(value => value + 1, 0);
  const unit = useUnit();
  const pins = unit ? {
    id: unit.part.id, pins: unit.part.pins.map((pin, index) => unit.connected[index] ? pin.name : null),
  } : null;
  const { leads, channels, fixed }: { leads: (Terminal | null)[]; channels: Channel[]; fixed: number } =
    JSON.parse(patches.project(voltage, JSON.stringify(pins)));
  function input(index: number, targets?: { terminal: Terminal; name: string }[]) {
    return <Rsx view="LogicLead" snapshot={{ index, fixed, output: clocks, current: leads[index],
      targets, nodes: targets || index < fixed ? [] : nodes }}
      send={command => { patches.connect(voltage, JSON.stringify(command)); refresh(); }} />;
  }
  return { channels, input };
}
