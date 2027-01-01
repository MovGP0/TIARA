import DockCommand from "./commands.json";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { InstrumentControl, InstrumentView } from "./toolView";

export type WindowLayout = {
  channel?: string; session: string; tabs: { session: string; label: string }[]; windows: { id: string; label: string }[];
};
export type SelectWindowTabCommand = { type: "SelectWindowTabCommand"; session: string };
export type WindowDestination = { kind: "new" } | { kind: "main" } | { kind: "window"; id: string };
export type MoveWindowTabCommand = { type: "MoveWindowTabCommand"; session: string; destination: WindowDestination };
export type InstrumentSnapshotQuery = { type: "InstrumentSnapshotQuery" };
export type InstrumentSnapshotResponse = { type: "InstrumentSnapshotResponse"; view: InstrumentView & WindowLayout };
export type InstrumentUpdatedEvent = { type: "InstrumentUpdatedEvent"; view: InstrumentView & WindowLayout };
export type InstrumentControlCommand = { type: "InstrumentControlCommand"; control: InstrumentControl & { session: string } };
export type RedockInstrumentCommand = { type: "RedockInstrumentCommand" };
export type DocumentUpdatedEvent = { type: "DocumentUpdatedEvent"; view: InstrumentView & WindowLayout };
export type WindowMessage = DocumentUpdatedEvent | InstrumentSnapshotQuery | InstrumentSnapshotResponse | InstrumentUpdatedEvent |
  InstrumentControlCommand | RedockInstrumentCommand | SelectWindowTabCommand | MoveWindowTabCommand;

// One address per attachment, never reused even when the same tab detaches again.
export interface ToolBus {
  send(id: string, message: WindowMessage): Promise<void>;
  subscribe(id: string, receive: (message: WindowMessage) => void): Promise<() => void>;
}

export const toolBus: ToolBus = {
  send: (id, message) => invoke(DockCommand.InstrumentMessage, { id, message }),
  subscribe: (id, receive) => listen<[string, WindowMessage]>("tiara:instrument", ({ payload }) => {
    if (payload[0] === id) { receive(payload[1]); }
  }),
};
