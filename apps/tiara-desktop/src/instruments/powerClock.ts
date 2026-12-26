/** The DC bench keeps old numeric timestamps while they are exact.
 * Larger ticks cross the IPC boundary as decimal picoseconds.
 */
export type Tick = number | string;
export const clockSeconds = 1_000_000;
export const maxPs = BigInt(clockSeconds) * 1_000_000_000_000n;

export function tickPs(value: Tick): bigint
{
  if (typeof value === "number" ? !Number.isSafeInteger(value) || value < 0 : !/^\d{1,19}$/.test(value))
  { throw new RangeError("Invalid DC bench timestamp."); }
  const ps = BigInt(value);
  if (ps > maxPs) { throw new RangeError("DC bench timestamp exceeds the clock."); }
  return ps;
}

export function toTick(ps: bigint): Tick
{
  if (ps < 0n || ps > maxPs) { throw new RangeError("DC bench timestamp exceeds the clock."); }
  return ps <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(ps) : String(ps);
}

function decimal(ps: bigint, places: number)
{
  const digits = String(ps).padStart(places + 1, "0");
  if (!places) { return digits; }
  const part = digits.slice(-places).replace(/0+$/, "");
  return digits.slice(0, -places) + (part ? "." + part : "");
}

export function tickSeconds(value: Tick): string
{
  return decimal(tickPs(value), 12);
}

/** Keep short events legible without rounding away a neighbouring tick. */
export function tickReading(value: Tick)
{
  const ps = tickPs(value);
  if (ps === 0n || ps >= 1_000_000_000_000n) { return decimal(ps, 12) + " s"; }
  if (ps >= 1_000_000_000n) { return decimal(ps, 9) + " ms"; }
  if (ps >= 1_000_000n) { return decimal(ps, 6) + " µs"; }
  if (ps >= 1_000n) { return decimal(ps, 3) + " ns"; }
  return decimal(ps, 0) + " ps";
}

/** Parse an advance in seconds without passing its fractional digits through
 * binary64. A partial picosecond must not silently become the next tick.
 */
export function advanceTicks(input: string): Tick | null
{
  const text = input.trim();
  if (text.length > 32) { return null; }
  const parts = /^(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$/.exec(text);
  if (!parts) { return null; }
  const [, whole, fraction = "", exponent = "0"] = parts;
  const scale = 12 + Number(exponent) - fraction.length;
  if (scale > 18 || scale < -32) { return null; }
  const digits = BigInt(whole + fraction);
  const divisor = 10n ** BigInt(Math.max(-scale, 0));
  if (!digits || digits % divisor !== 0n) { return null; }
  const ps = digits / divisor * 10n ** BigInt(Math.max(scale, 0));
  return ps <= maxPs ? toTick(ps) : null;
}

/** Sum each programmed interval independently so a short row following
 * a long row still contributes to the preview's total time.
 */
export function pageDuration(groups: { seconds: number }[])
{
  const total = groups.reduce((sum, group) =>
    sum + tickPs(advanceTicks(String(group.seconds)) ?? Math.round(group.seconds * 1e12)), 0n);
  return decimal(total, 12) + " s";
}
