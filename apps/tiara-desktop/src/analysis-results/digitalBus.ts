import type { DigitalLane } from "../analysis";
import type { PlotState } from "./resultPlot";

/** Checked entries follow the display order, most significant member first. */
export interface DigitalBus { numbers: number; checked: boolean[] }

const invalid = "?";
const formats = ["Binary", "Octal", "Decimal", "Hexadecimal"];
const binary = /^[01]+$/;

export function busNumber(bits: string, numbers: number): string
{
  if (numbers === 2)
  {
    // Decimal uses a signed 32-bit accumulator. Never present a negative
    // value or silently discard significant bits of a wider bus.
    const significant = bits.replace(/^0+/, "");
    return binary.test(bits) && significant.length <= 31 ? String(parseInt(significant || "0", 2)) : invalid;
  }
  if (numbers !== 1 && numbers !== 3) { return bits; }
  const width = numbers === 1 ? 3 : 4;
  let result = "";
  // Groups are aligned at the least significant bit. Preserve leading zeros
  // and mark just the group containing an indeterminate state.
  for (let end = bits.length % width || width; end <= bits.length; end += width)
  {
    const group = bits.slice(Math.max(0, end - width), end);
    result += binary.test(group) ? parseInt(group, 2).toString(16).toUpperCase() : invalid;
  }
  return numbers === 3 ? result + "h" : result;
}

/** Resolve one lane once per view, without changing its provider's events.
 * Clearing the entire checklist restores all members, not an empty bus. */
export function digitalBus(lane: DigitalLane, state: PlotState | undefined, index: number)
{
  const bus = state?.styles[index]?.bus ?? lane.bus;
  const checks = bus?.checked;
  const filtered = checks?.length === lane.members.length && checks.some(Boolean) && !checks.every(Boolean);
  const indexes = filtered ? checks.flatMap((checked, i) => checked ? [i] : []) : undefined;
  const members = indexes ? indexes.map(i => lane.members[i]) : lane.members;
  const numbers = members.length ? bus?.numbers ?? 0 : 0;
  const format = numbers ? formats[numbers] : undefined;
  const select = (raw: string) => indexes ? indexes.map(i => raw[i]).join("") : raw;
  function cells(raw: string): string[]
  {
    if (!members.length) { return [raw]; }
    const bits = select(raw);
    return format ? [busNumber(bits, numbers), ...bits] : [...bits];
  }
  function readout(raw: string)
  {
    if (!members.length) { return raw; }
    const bits = select(raw);
    const named = members.map((name, bit) => name + " = " + bits[bit]).join(", ");
    return format ? busNumber(bits, numbers) + " (" + named + ")" : named;
  }
  return {
    members, format, cells, readout, select,
    value: (raw: string) => busNumber(select(raw), numbers),
    columns: format ? [format, ...members] : members,
  };
}

export function memberNames(lane: DigitalLane, state: PlotState | undefined, index: number): string[]
{
  return digitalBus(lane, state, index).members;
}
