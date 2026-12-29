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

const levels = [0.2, 0.5, 1, 2, 5];

/** Constant normalized resistance circles and reactance arcs in the Γ plane. */
export function SmithGrid({ x, y, axes, grid, compact }: {
  x: (v: number) => number; y: (v: number) => number; axes: boolean; grid: boolean; compact?: boolean;
})
{
  const radius = x(1) - x(0);
  return <g data-smith-grid="" pointerEvents="none">
    <g fill="none" stroke="currentColor">
      {axes && <><circle cx={x(0)} cy={y(0)} r={radius} /><path d={`M${x(-1)} ${y(0)}H${x(1)}`} /></>}
      {grid && <g opacity={0.45}>
        {levels.map(r => <circle key={r} cx={x(r / (1 + r))} cy={y(0)} r={radius / (1 + r)} />)}
        {levels.flatMap(v => [v, -v]).map(v =>
        {
          const arc = radius / Math.abs(v);
          const re = (v * v - 1) / (v * v + 1);
          const im = 2 * v / (v * v + 1);
          return <path key={v} d={["M", x(re), y(im), "A", arc, arc, 0, 0, v < 0 ? 1 : 0, x(1), y(0)].join(" ")} />;
        })}
      </g>}
    </g>
    {axes && grid && !compact && <g textAnchor="middle">
      {levels.map(r => <text key={r} x={x((r - 1) / (r + 1)) - 8} y={y(0) - 5}>{r}</text>)}
      {[-2, -1, -0.5, 0.5, 1, 2].map(v => <text key={v}
        x={x(1.09 * (v * v - 1) / (v * v + 1))} y={y(2.18 * v / (v * v + 1)) + 4}>{v > 0 ? "+" : "−"}j{Math.abs(v)}</text>)}
    </g>}
  </g>;
}
