import { Rsx } from "../Rsx";
import type { Scope } from "../scopeTypes";
import type { Bus, BusMatch } from "../scopeTrigger.ts";
import { download } from "./ScopeFiles";

type BusCommand = { type: "UpdateCommand"; bus: Bus; on: BusMatch } | { type: "DownloadCommand"; csv: string };

export function ScopeBus({ channels, units, bus, on, set, scope }: {
  channels: string[]; units: string[]; bus: Bus; on: BusMatch; set: (bus: Bus, on: BusMatch) => void; scope?: Scope;
})
{
  return <Rsx view="ScopeBus" snapshot={{ channels, units, bus, on, decoded: scope?.capture?.decoded ?? [] }}
    send={(command: BusCommand) => command.type === "DownloadCommand"
      ? download("scope-bus.csv", "text/csv;charset=utf-8", command.csv)
      : set(command.bus, command.on)} />;
}
