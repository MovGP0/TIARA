import type { LogicCapture } from "./digitalTypes";

export interface ParallelConfig
{
  lanes: number[];
  clock: number | null;
  falling: boolean;
  inverted: boolean;
  msbFirst: boolean;
  radix: number;
}

/** All changes at a clock tick settle before sampling the word. */
export function parallelEvents(capture: LogicCapture, config: ParallelConfig)
{
  const { lanes, clock, falling, inverted, msbFirst, radix } = config;
  const data = (msbFirst ? lanes : [...lanes].reverse()).map(i => capture.channels[i]);
  if (data.some(edges => !edges.length)) { return []; }
  const times = clock == null
    ? [...new Set(data.flatMap(edges => edges.map(edge => edge.atPs)))].sort((a, b) => a - b)
    : capture.channels[clock].filter((edge, i, edges) =>
      i > 0 && edges[i - 1].level === (falling ? "high" : "low") &&
      edge.level === (falling ? "low" : "high")).map(edge => edge.atPs);
  const index = lanes.map(() => 0);
  const levels = { high: inverted ? "0" : "1", low: inverted ? "1" : "0", dontCare: "X", highImpedance: "Z" };
  return times.map(atPs =>
  {
    const bits = data.map((edges, i) =>
    {
      while (index[i] + 1 < edges.length && edges[index[i] + 1].atPs <= atPs) { index[i]++; }
      return levels[edges[index[i]].level];
    }).join("");
    const value = radix === 2 || /[XZ]/.test(bits) ? bits : parseInt(bits, 2).toString(radix).toUpperCase();
    return { atPs, bits, value };
  });
}
