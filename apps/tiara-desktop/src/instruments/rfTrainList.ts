export interface RFTrainRow { onSeconds: number; offSeconds: number; repeat: number }
export interface RFTrainSettings { enabled: boolean; rows: RFTrainRow[] }

const time = /^([+]?(?:\d+(?:\.\d*)?|\.\d+))(?:e([+-]?\d+))?\s*(ns|us|µs|μs|ms|s)?$/i;
const units: Record<string, number> = { ns: -9, us: -6, "µs": -6, "μs": -6, ms: -3, s: 0 };

function duration(text: string, line: number)
{
  const match = time.exec(text);
  if (!match) { throw new Error("Line " + line + " needs a time in ns, µs, ms or s."); }
  const exponent = units[(match[3] ?? "us").toLowerCase()] + Number(match[2] ?? "0");
  const seconds = Number(match[1] + "e" + exponent);
  const ticks = Math.round(seconds * 1e12);
  if (!Number.isSafeInteger(ticks) || seconds < 1e-8)
  {
    throw new Error("Line " + line + " needs at least 10 ns per interval within the simulation clock.");
  }
  // The instrument's DwellTime column may be displayed to fewer decimal
  // places than its component times. Use that precision only for checking
  // the redundant total. Playback always uses the individual intervals.
  const digits = match[1].split(".")[1]?.length ?? 0;
  const tolerance = digits ? 0.5 * 10 ** (exponent + 12 - digits) : 0;
  return { seconds, ticks, tolerance };
}

function fields(text: string)
{
  const separator = text.includes(",") ? "," : text.includes(";") ? ";" : text.includes("\t") ? "\t" : null;
  const columns = separator ? text.split(separator) : text.replace(/(\d)\s+(?=(?:ns|us|µs|μs|ms|s)\b)/gi, "$1").split(/\s+/);
  return columns.map(value => value.trim().replace(/^"([^"]*)"$/, "$1").trim());
}

export function readRFTrain(text: string): RFTrainRow[]
{
  const rows: RFTrainRow[] = [];
  let size = 0;
  let elapsed = 0;
  for (const [i, raw] of text.split(/\r\n?|\n/).entries())
  {
    if (!raw.trim()) { continue; }
    const parts = fields(raw.trim());
    const line = i + 1;
    if (!size)
    {
      size = parts.length;
      const title = parts.join(",").replaceAll(" ", "").toLowerCase();
      if (["sn,ontime,offtime,repeat,dwelltime", "sn,ontime,offtime,repeat", "ontime,offtime,repeat",
        "ontime,offtime", "on,off,repeat", "on,off"].includes(title)) { continue; }
    }
    if (parts.length !== size || size < 2 || size > 5)
    {
      throw new Error("Line " + line + " needs OnTime, OffTime and optional Repeat, or a numbered train row.");
    }
    if (size >= 4)
    {
      const serial = parts.shift() ?? "";
      if (!/^\d+$/.test(serial) || Number(serial) !== rows.length + 1)
      {
        throw new Error("Line " + line + " must start with pulse set " + (rows.length + 1) + ".");
      }
    }
    const on = duration(parts[0], line);
    const off = duration(parts[1], line);
    const repeat = Number(parts[2] ?? 1);
    if (!/^\d+$/.test(parts[2] ?? "1") || repeat < 1 || repeat > 0xffff_ffff)
    {
      throw new Error("Line " + line + " needs a positive whole repeat count up to 4294967295.");
    }
    const ticks = (on.ticks + off.ticks) * repeat;
    elapsed += ticks;
    if (!Number.isSafeInteger(elapsed)) { throw new Error("Line " + line + " exceeds the simulation clock."); }
    if (parts.length === 4)
    {
      const dwell = duration(parts[3], line);
      if (Math.abs(ticks - dwell.ticks) > dwell.tolerance)
      {
        throw new Error("Line " + line + ": DwellTime must match (OnTime + OffTime) × Repeat.");
      }
    }
    rows.push({ onSeconds: on.seconds, offSeconds: off.seconds, repeat });
    if (rows.length > 65535) { throw new Error("Use at most 65535 pulse sets."); }
  }
  if (!rows.length) { throw new Error("The pulse train is empty."); }
  return rows;
}

export function dwellPs(row: RFTrainRow)
{
  return (Math.round(row.onSeconds * 1e12) + Math.round(row.offSeconds * 1e12)) * row.repeat;
}
