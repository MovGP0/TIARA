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
  switch (message.type)
  {
    case "CircuitChangedEvent": {
      const { sheet } = message;
      const next = tabs.filter(tab =>
      {
        if (tab.owner !== sheet.interactiveOwner)
        {
          return tab.documentId !== sheet.documentId && sheet.documents?.some(doc => doc.id === tab.documentId);
        }
        if (tab.id === undefined) { return true; }
        if (tab.kind && !sheet.parts.some(part => part.id === tab.id && part.kind === tab.kind)) { return false; }
        switch (tab.device)
        {
          case "voltmeter": case "ammeter":
            return sheet.quickMeters?.some(m => m.id === tab.id && m.device === tab.device);
          case "impedance": case "lcr": return sheet.impedanceMeters?.some(m => m.id === tab.id);
          default: return !!tab.kind;
        }
      });
      return next.length === tabs.length ? tabs : next;
    }
    case "SelectInstrumentCommand": {
      const selected = tabs.find(tab => tab.owner === message.owner && tab.session === message.session);
      return selected ? [...tabs.filter(tab => tab !== selected), selected] : tabs;
    }
    case "CloseInstrumentCommand":
      return tabs.filter(tab => tab.owner !== message.owner || tab.session !== message.session);
    case "OpenInstrumentCommand": {
      const { instrument, owner, documentId, session, kind } = message;
      const { device, id } = instrument;
      const peers = tabs.filter(tab => tab.owner === owner && tab.device === device);
      const existing = peers.find(tab => tab.id === id && (!instrument.slot || tab.slot === instrument.slot));
      let slot = instrument.slot ?? 1;
      while (peers.some(tab => tab.slot === slot)) { slot++; }
      // A fresh object requests focus while the session identity stays stable.
      const order = 1 + Math.max(0, ...tabs.map(tab => tab.order));
      const tab = existing ? { ...existing } : { device, id, owner, documentId, session, slot, kind, order };
      return [...tabs.filter(item => item !== existing), tab];
    }
  }
}
