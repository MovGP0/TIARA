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

export const names = { uart: "RS232", i2c: "I²C", spi: "SPI", can: "CAN", lin: "LIN", flexRay: "FlexRay", i2s: "I²S" };
export const defaults: Record<Bus["protocol"], Bus> = {
  uart: { protocol: "uart", rx: 0, tx: null, baud: 115200, width: 8, lsb: true, inverted: false, parity: "none", stopHalves: 2 },
  i2c: { protocol: "i2c", clock: 0, data: 1 },
  spi: { protocol: "spi", clock: 0, mosi: 1, miso: null, select: 2, activeLow: true, timeoutPs: 1000000,
    falling: false, width: 8, lsb: false },
  can: { protocol: "can", input: 0, baud: 500000, samplePercent: 75 },
  lin: { protocol: "lin", input: 0, baud: 19200, length: 8, enhanced: true },
  flexRay: { protocol: "flexRay", input: 0, baud: 10000000, channelB: false },
  i2s: { protocol: "i2s", clock: 0, ws: 1, data: 2, falling: false, alignment: "i2s", width: 16 },
};

export const conditions = {
  observe: "Decode only", error: "Error", data: "Data", identifier: "Identifier", frame: "Frame",
  parity: "Parity error", framing: "Framing error", start: "Start", restart: "Repeated start", stop: "Stop",
  missingAck: "Missing ACK", address: "Address", sync: "Sync", symbol: "CAS / MTS symbol",
  rx: "RX value", tx: "TX value", mosi: "MOSI word", miso: "MISO word", left: "Left word", right: "Right word",
};

export function qualifiers(bus: Bus): SerialSettings["on"][]
{
  const result: SerialSettings["on"][] = ["observe", "error"];
  switch (bus.protocol)
  {
    case "uart":
      result.push("data", "framing");
      if (bus.parity !== "none") { result.push("parity"); }
      if (bus.rx !== null) { result.push("rx"); }
      if (bus.tx !== null) { result.push("tx"); }
      break;
    case "i2c": result.push("address", "data", "start", "restart", "stop", "missingAck"); break;
    case "spi":
      result.push("data");
      if (bus.mosi !== null) { result.push("mosi"); }
      if (bus.miso !== null) { result.push("miso"); }
      break;
    case "can": result.push("frame", "identifier", "data", "missingAck"); break;
    case "lin": result.push("frame", "sync", "identifier"); break;
    case "flexRay": result.push("frame", "symbol", "identifier"); break;
    case "i2s": result.push("left", "right"); break;
  }
  return result;
}

export function bounds({ bus, on }: SerialSettings)
{
  const width = "width" in bus ? bus.width : bus.protocol === "lin" ? 6 : bus.protocol === "flexRay" ? 11 :
    bus.protocol === "can" ? (on === "identifier" ? 29 : 32) : on === "address" ? 7 : 8;
  const min = bus.protocol === "i2s" ? -(2 ** (width - 1)) : 0;
  return { min, max: min + 2 ** width - 1 };
}

const hex = (n: number) => n.toString(16).padStart(2, "0").toUpperCase();

export function details(e: SerialEvent)
{
  const audio = e.kind === "Left" || e.kind === "Right";
  const char = e.kind === "RX" || e.kind === "TX";
  return [
    e.id !== null && "ID 0x" + hex(e.id),
    e.cycle !== null && "Cycle " + e.cycle,
    e.value !== null && !e.bytes.length && (audio ? String(e.value) : "0x" + hex(e.value)),
    char && e.value !== null && e.value >= 32 && e.value < 127 && "‘" + String.fromCharCode(e.value) + "’",
    e.bytes.map(hex).join(" "),
    e.checksum !== null && "Checksum 0x" + hex(e.checksum),
    e.ack !== null && (e.ack ? "ACK" : "NACK"),
  ].filter(Boolean).join(" · ");
}
