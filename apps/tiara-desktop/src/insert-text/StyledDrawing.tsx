import { useMemo, useState } from "react";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout, EquationText } from "../formatted-text/types";
import type { TextAppearance, TextProperties } from "../types";
import { annotationScale, styledEquation, textColor, textFont } from "./appearance";

interface Props
{
  content: EquationText;
  label: string;
  properties?: TextProperties;
  frame?: TextAppearance;
}

export function StyledDrawing({ content, label, properties, frame }: Props)
{
  const [layout, setLayout] = useState<EquationLayout>();
  const font = useMemo(() => textFont(properties, frame?.background), [properties, frame?.background]);
  const equation = useMemo(() => styledEquation(content, properties), [content, properties]);
  const scale = annotationScale(properties);
  const width = Math.ceil((layout?.width ?? 300) * scale) + 20;
  const height = Math.ceil((layout?.height ?? 100) * scale) + 20;
  return <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label}>
    {frame && (frame.background != null || frame.border !== "none") &&
      <rect x={6} y={6} width={width - 12} height={height - 12}
        fill={frame.background == null ? "none" : textColor(frame.background) ?? "var(--sheet)"}
        stroke={frame.border === "none" ? "none" : font?.color ?? "currentColor"}
        strokeDasharray={frame.border === "dotted" ? "1 2" : undefined} />}
    <g transform={`translate(10 10) scale(${scale})`}><EquationDrawing content={equation} font={font} onLayout={setLayout} /></g>
  </svg>;
}
