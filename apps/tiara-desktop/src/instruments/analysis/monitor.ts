import { crosses, summary, type Edge } from "./measurements.ts";
import type { Scope } from "../scopeTypes.ts";

type Batch = Scope["monitor"];
export interface Dvm
{
  source: number;
  mode: "mean" | "ac" | "rms";
  limits: "off" | "inside" | "outside";
  low: number;
  high: number;
}

export function voltage(batch: Batch, config: Dvm)
{
  const data = batch?.channels[config.source];
  if (!data || !batch || data.length !== batch.atPs.length) { return undefined; }
  const value = summary(data)?.[config.mode];
  if (value === undefined) { return undefined; }
  const inside = config.low <= value && value <= config.high;
  const alert = config.limits === "inside" ? inside : config.limits === "outside" && !inside;
  return { value, alert };
}

export interface Counter
{
  source: number;
  mode: "frequency" | "period" | "total";
  edge: Edge;
  level: number;
  digits: number;
}

// TIARA simulation gates are 1, 10, 100 and 1000 ms, respectively.
// These are explicit simulation choices, not hardware timing specifications.
export const gateSeconds = (digits: number) => 10 ** (digits - 6);

export class Gate
{
  count = 0;
  period?: number;
  elapsed = 0;
  private previous?: { value: number; ps: number };
  private start?: number;
  private first?: number;
  private last?: number;
  private edges = 0;

  reset(batch?: Batch)
  {
    this.count = 0;
    this.period = undefined;
    this.previous = undefined;
    this.start = this.first = this.last = undefined;
    this.edges = this.elapsed = 0;
    this.ignoreThrough = batch?.atPs.at(-1);
  }

  private ignoreThrough?: number;

  feed(batch: Batch, config: Counter)
  {
    const data = batch?.channels[config.source];
    if (!data || !batch || !data.length || data.length !== batch.atPs.length) { return; }
    const duration = Math.round(gateSeconds(config.digits) * 1e12);
    if ((batch.atPs.at(-1) ?? 0) < (this.previous?.ps ?? this.ignoreThrough ?? 0)) { this.reset(); }
    for (let i = 0; i < data.length; i++)
    {
      const ps = batch.atPs[i], value = data[i];
      if (ps <= (this.ignoreThrough ?? -1) || (this.previous && ps <= this.previous.ps)) { continue; }
      this.start ??= ps;
      if (this.previous && crosses(this.previous.value, value, config.level, config.edge))
      {
        const edge = this.previous.ps + (ps - this.previous.ps) *
          ((config.level - this.previous.value) / (value - this.previous.value));
        this.advance(edge, duration);
        this.count++;
        this.edges++;
        this.first ??= edge;
        this.last = edge;
      }
      this.advance(ps, duration);
      this.previous = { ps, value };
    }
  }

  /** Gates are half-open. Average only whole edge intervals inside a gate. */
  private advance(ps: number, duration: number)
  {
    const start = this.start!;
    const completed = Math.floor((ps - start) / duration);
    if (completed > 0)
    {
      this.period = completed === 1 && this.edges > 1 ?
        (this.last! - this.first!) * 1e-12 / (this.edges - 1) : undefined;
      this.edges = 0;
      this.first = this.last = undefined;
      this.start = start + completed * duration;
    }
    this.elapsed = (ps - this.start!) * 1e-12;
  }
}
