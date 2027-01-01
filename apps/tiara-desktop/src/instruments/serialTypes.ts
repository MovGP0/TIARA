import { serial_bounds, serial_conditions, serial_details, serial_protocols, serial_qualifiers } from "../wasm.ts";

export type Bus =
  | { protocol: "uart"; rx: number | null; tx: number | null; baud: number; width: number;
    lsb: boolean; inverted: boolean; parity: "none" | "even" | "odd"; stopHalves: number }
  | { protocol: "i2c"; clock: number; data: number }
  | { protocol: "spi"; clock: number; mosi: number | null; miso: number | null; select: number | null;
    activeLow: boolean; timeoutPs: number; falling: boolean; width: number; lsb: boolean }
  | { protocol: "can"; input: number; baud: number; samplePercent: number }
  | { protocol: "lin"; input: number; baud: number; length: number; enhanced: boolean }
  | { protocol: "flexRay"; input: number; baud: number; channelB: boolean }
  | { protocol: "i2s"; clock: number; ws: number; data: number; falling: boolean;
    alignment: "i2s" | "left" | "right"; width: number };

export interface SerialSettings
{
  bus: Bus;
  on: keyof typeof conditions;
  value: number;
  compare: "equal" | "greater" | "less";
}

export type SerialEventKind =
  | "RX" | "TX" | "MOSI" | "MISO" | "Start" | "Restart"
  | "Stop" | "Sync" | "CAN" | "Remote" | "CAN extended" | "Remote extended"
  | "LIN" | "FlexRay A" | "FlexRay B" | "CAS/MTS" | "Left" | "Right"
  | "I²C" | "I²S" | "Data" | "Write" | "Read";
export type SerialError =
  | "Truncated" | "No stop observed" | "Parity" | "Framing" | "Unknown (X)" | "High impedance (Z)"
  | "Partial byte" | "Partial word" | "Missing clock" | "Missing sync" | "Identifier parity" | "Checksum"
  | "Clock / byte start" | "Clock / frame start" | "Header" | "Frame end" | "CRC" | "Clock / start sequence"
  | "Stuff";

export interface SerialEvent
{
  startPs: number;
  endPs: number;
  kind: SerialEventKind;
  id: number | null;
  value: number | null;
  bytes: number[];
  ack: boolean | null;
  checksum: number | null;
  cycle: number | null;
  error: SerialError | null;
}

type Condition =
  | "observe" | "error" | "data" | "identifier" | "frame" | "parity" | "framing" | "start" | "restart" | "stop"
  | "missingAck" | "address" | "sync" | "symbol" | "rx" | "tx" | "mosi" | "miso" | "left" | "right";
type Protocol = Bus["protocol"];
const protocols: [Protocol, string, Bus][] = JSON.parse(serial_protocols());
export const names = Object.fromEntries(protocols.map(([id, name]) => [id, name])) as Record<Protocol, string>;
export const defaults = Object.fromEntries(protocols.map(([id, , bus]) => [id, bus])) as Record<Protocol, Bus>;
export const conditions = Object.fromEntries(JSON.parse(serial_conditions())) as Record<Condition, string>;

export function qualifiers(bus: Bus): Condition[] {
  return JSON.parse(serial_qualifiers(JSON.stringify(bus)));
}

export function bounds(settings: SerialSettings) {
  const [min, max] = serial_bounds(JSON.stringify(settings));
  return { min, max };
}

export function details(event: SerialEvent) {
  return serial_details(JSON.stringify(event));
}
