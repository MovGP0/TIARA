import { ResultBus, result_bus_number as busNumber } from "../wasm.ts";
import type { DigitalLane } from "../analysis";
import type { PlotState } from "./resultPlot";

export { busNumber };

/** Checked entries follow the display order, most significant member first. */
export interface DigitalBus { numbers: number; checked: boolean[] }

export function digitalBus(lane: DigitalLane, state: PlotState | undefined, index: number) {
  const bus = state?.styles[index]?.bus ?? lane.bus;
  const display = new ResultBus(lane.members, bus?.numbers ?? 0, new Uint8Array(bus?.checked?.map(Number) ?? []));
  const members = display.subset() ?? lane.members;
  const format = display.format();
  return {
    members, format, columns: format ? [format, ...members] : members,
    cells: (raw: string) => display.cells(raw),
    readout: (raw: string) => display.readout(raw),
    select: (raw: string) => display.select(raw),
    value: (raw: string) => display.value(raw),
  };
}

export function memberNames(lane: DigitalLane, state: PlotState | undefined, index: number): string[] {
  return digitalBus(lane, state, index).members;
}
