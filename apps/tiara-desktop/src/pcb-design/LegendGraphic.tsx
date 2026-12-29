import type { Legend } from "./types";

/** Canvas and printed artwork share the same centre and board-space transform. */
export function LegendGraphic({ legend }: { legend: Legend })
{
  const { text, at: [x, y], height, rotation, mirrored, layer } = legend;
  return <g data-legend-layer={layer}
    transform={`translate(${x} ${y}) rotate(${rotation}) scale(${mirrored ? -1 : 1} 1)`}>
    <text fill="currentColor" stroke="none" textAnchor="middle" dominantBaseline="central"
      fontFamily="Arial, sans-serif" fontSize={height} style={{ whiteSpace: "pre" }}>{text}</text>
  </g>;
}
