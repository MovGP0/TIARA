import { Rsx } from "../instruments/Rsx";
import type { Range } from "./resultPlot";

// Keep both reflection coordinates on the same physical scale after zoom or resize.
export function smithRange(range: Range, height = 310): Range
{
  const [left, right, bottom, top] = range;
  const scale = Math.max((right - left) / 740, (top - bottom) / height);
  const x = (left + right) / 2;
  const y = (bottom + top) / 2;
  return [x - 370 * scale, x + 370 * scale, y - height / 2 * scale, y + height / 2 * scale];
}

interface Props {
  x: (v: number) => number; y: (v: number) => number; axes: boolean; grid: boolean; compact?: boolean;
}

// The normalized Smith plane has an affine projection on both axes.
export function smithSnapshot({ x, y, axes, grid, compact }: Props)
{
  return { origin: [x(0), y(0)], unit: [x(1), y(1)], axes, grid, compact };
}

export function SmithGrid(props: Props)
{
  return <Rsx svg view="SmithGrid" snapshot={smithSnapshot(props)} />;
}
