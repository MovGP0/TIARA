import { useState } from "react";
import { Rsx } from "../Rsx";
import type { Scope, ScopeSettings } from "../scopeTypes";
import { newBus, type Input, type Bus, type Decoded, type BusMatch } from "../scopeTrigger.ts";

function save(events: Decoded[])
{
  const rows = events.map(e => [e.startSeconds,e.endSeconds,e.kind,e.id,e.extended,e.value,e.bytes.join(" "),e.ack,e.error].join(","));
  const file = new Blob([["start_s,end_s,event,id,extended,value,bytes,ack,error", ...rows].join("\r\n")],{type:"text/csv;charset=utf-8"});
  const link = document.createElement("a");
  link.download = "scope-bus.csv";
  link.href = URL.createObjectURL(file);
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href),30000);
}

function matcher(event: string, width: number): BusMatch
{
  return { event, ...(event === "address" && { address:0 }),
    ...(event === "identifier" && { remote:false }),
    ...(["identifier","combined"].includes(event) && { id:0,extended:false }),
    ...(["data","combined"].includes(event) && { value:0,mask:2**width-1 }) };
}

export function ScopeBus({ settings, bus: b, on, set, scope }: {
  settings: ScopeSettings; bus: Bus; on: BusMatch; set: (bus: Bus, on: BusMatch) => void; scope?: Scope;
})
{
  type Line = { type: "Bit"; index: number } | { type: "Clock" | "Data" | "Select" | "Serial" };
  type Command =
    | { type: "ProtocolCommand"; protocol: Bus["protocol"] }
    | { type: "EventCommand"; event: string }
    | { type: "EditCommand"; patch: Partial<Bus> }
    | { type: "MatchCommand"; patch: Partial<BusMatch> }
    | { type: "InputCommand"; line: Line; input: Input | null }
    | { type: "WidthCommand"; width: number }
    | { type: "RadixCommand"; radix: string }
    | { type: "OffsetCommand"; offset: number }
    | { type: "ExportCommand" };

  const [offset, setOffset] = useState(0);
  const [radix, setRadix] = useState("hex");
  const events = scope?.capture?.decoded ?? [];
  const width = "width" in b ? b.width : b.protocol === "parallel" ? 4 : b.protocol === "can" ? 32 : 8;

  function assign(line: Line, input: Input | null) {
    switch (line.type) {
      case "Bit": return b.protocol === "parallel" &&
        set({ ...b, bits: b.bits.map((prior, i) => line.index === i ? input : prior) }, on);
      case "Clock":
        if (b.protocol === "parallel") { return set({ ...b, clock: input }, on); }
        return "clock" in b && input && set({ ...b, clock: input }, on);
      case "Data": return "data" in b && input && set({ ...b, data: input }, on);
      case "Select": return b.protocol === "spi" && set({ ...b, select: input }, on);
      case "Serial": return "input" in b && input && set({ ...b, input }, on);
    }
  }

  return <Rsx view="ScopeBus" snapshot={{
    channels: settings.channels.map((v, i) => "CH" + (i + 1) + (v.label ? " · " + v.label : "")),
    units: settings.channels.map(v => v.unit ?? "V"),
    bus: b, on, radix, offset, decoded: events,
  }} send={(command: Command) => {
    switch (command.type) {
      case "ProtocolCommand": return set(newBus(command.protocol), { event: "observe" });
      case "EventCommand": return set(b, matcher(command.event, width));
      case "EditCommand": return set({ ...b, ...command.patch } as Bus, on);
      case "MatchCommand": return set(b, { ...on, ...command.patch, ...("extended" in command.patch && { id: 0 }) });
      case "InputCommand": return assign(command.line, command.input);
      case "WidthCommand": return "width" in b && set({ ...b, width: command.width }, matcher(on.event, command.width));
      case "RadixCommand": return setRadix(command.radix);
      case "OffsetCommand": return setOffset(command.offset);
      case "ExportCommand": return save(events);
    }
  }} />;
}
