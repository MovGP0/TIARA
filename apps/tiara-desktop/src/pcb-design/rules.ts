import type { Rules } from "./types";

export const defaults: Rules = { layers: 1, grid: 0.25, clearance: 0.2, width: 0.25, classes: [], nets: [] };

export function trackWidth(rules: Rules, net: string)
{
  const rule = rules.nets.find(item => item.net === net);
  return rule?.width ?? rules.classes.find(item => item.name === rule?.class)?.width ?? rules.width;
}

export const layers = [
  { count: 1, label: "1 · Front" },
  { count: 2, label: "2 · Front and back" },
  { count: 4, label: "4 · Front, back and two inner planes" },
];

export function format(value: number)
{
  return String(Number(value.toPrecision(10)));
}
