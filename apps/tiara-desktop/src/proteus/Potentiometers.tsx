import { Rsx } from "../instruments/Rsx";
import type { Report } from "./Proteus";

export interface Wiper
{
  device: number;
  state: string;
  ohms: number;
  nets: [number, number, number];
  arms: [string | null, string | null];
}

export interface WiperAssignment { device: number; basisPoints: number }

function position(text: string)
{
  const match = /^(\d{1,2})(?:[.,](\d{1,2}))?$/.exec(text.trim());
  if (!match) { return null; }
  const points = 100 * Number(match[1]) + Number((match[2] ?? "").padEnd(2, "0"));
  return points || null;
}

type Entries = Record<number, string>;

export function assignments(wipers: Wiper[], entries: Entries): WiperAssignment[]
{
  return wipers.flatMap(({ device }) =>
  {
    const basisPoints = position(entries[device] ?? "");
    return basisPoints ? [{ device, basisPoints }] : [];
  });
}

interface Props
{
  report: Report;
  entries: Entries;
  update: (next: Entries) => void;
  net: number | null;
  trace: (net: number) => void;
}

export function Potentiometers({ report, entries, update, net, trace }: Props)
{
  type Command = { type: "trace"; net: number } | { type: "edit"; device: number; value: string };
  return <Rsx<Command> view="ProteusPotentiometers"
    snapshot={{ wipers: report.wipers ?? [], devices: report.devices, entries, settings: assignments(report.wipers ?? [], entries), net }}
    send={command => command.type === "trace" ? trace(command.net) : update({ ...entries, [command.device]: command.value })} />;
}
