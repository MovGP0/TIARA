import {
  power_advance, power_clock_limit, power_duration, power_reading, power_seconds, power_tick, power_tick_ps,
} from "../wasm.ts";

/** Exact numeric timestamps below the JS boundary, decimal picoseconds above it. */
export type Tick = number | string;
export const maxPs = power_clock_limit();
export const clockSeconds = Number(maxPs / 1_000_000_000_000n);
export const tickPs: (value: Tick) => bigint = power_tick_ps;
export const tickSeconds: (value: Tick) => string = power_seconds;
export const tickReading: (value: Tick) => string = power_reading;
export const advanceTicks: (input: string) => Tick | null = power_advance;

export function toTick(ps: bigint): Tick {
  return power_tick(String(ps));
}

export function pageDuration(groups: { seconds: number }[]) {
  return power_duration(Float64Array.from(groups, group => group.seconds));
}
