import type { CurveStyle } from "./presentation";
import { markerGeometry } from "./markerGeometry";

interface Props
{
  segments: [number, number][][];
  style: CurveStyle;
  box: [number, number, number, number];
}

// FUN_01D2DE80 dispatches by the stored marker byte, independently of
// the line style. The cleared square behind the outline hides the trace.
function shape(kind: number, r: number)
{
  switch (kind)
  {
    case 1: return <circle r={r} />;
    case 2: return <path d={`M0 ${-r} L${r} ${r} H${-r} Z`} />;
    case 3: return <rect x={-r} y={-r} width={2 * r} height={2 * r} />;
    case 4: return <path d={`M0 ${-r} V${r}`} />;
    case 5: return <path d={`M${-r} ${-r} L${r} ${r} M${r} ${-r} L${-r} ${r}`} />;
    case 6: return <path d={`M0 ${-r} V${r} M${-r} 0 H${r}`} />;
    default: return null;
  }
}

export function CurveMarkers({ segments, style, box }: Props)
{
  const { markers } = style;
  if (!markers?.marker) { return null; }
  const { points, radius } = markerGeometry(segments, markers, box);
  if (!points.length) { return null; }
  const glyph = shape(markers.marker, radius);
  const half = radius + 1;
  return <g pointerEvents="none" aria-hidden="true" fill="none" stroke="currentColor"
    strokeDasharray="none" strokeWidth={style.lineWidth || 1}>
    {points.map(([x, y], index) => <g key={index} data-curve-marker={markers.marker} transform={`translate(${x} ${y})`}>
      <rect x={-half} y={-half} width={2 * half} height={2 * half} fill="var(--sheet, white)" stroke="none" />
      {glyph}
    </g>)}
  </g>;
}
