import { instrument_route } from "../wasm.ts";
import type { Device } from "./preferenceTypes";
import type { Snapshot } from "../types";

export type Instrument = { device: Device; id?: number; slot?: number };
export type InstrumentTab = Instrument & {
  owner: string; documentId?: string; session: string; slot: number; kind?: string; order: number;
};
export type OpenInstrumentCommand = {
  type: "OpenInstrumentCommand"; instrument: Instrument; owner: string; documentId?: string; kind?: string; session: string;
};
export type SelectInstrumentCommand = { type: "SelectInstrumentCommand"; owner: string; session: string };
export type CloseInstrumentCommand = { type: "CloseInstrumentCommand"; owner: string; session: string };
export type CircuitChangedEvent = { type: "CircuitChangedEvent"; sheet: Snapshot };
export type InstrumentMessage = OpenInstrumentCommand | SelectInstrumentCommand | CloseInstrumentCommand | CircuitChangedEvent;

export function route(tabs: InstrumentTab[], message: InstrumentMessage): InstrumentTab[]
{
  return instrument_route(tabs, message);
}
