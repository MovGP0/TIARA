import { useEffect, useMemo, useState } from "react";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout } from "../formatted-text/types";
import type { ResultTextContent } from "./resultText";

function contrastingInk(color: string)
{
  const [red, green, blue] = [1, 3, 5].map((at) =>
  {
    const channel = Number.parseInt(color.slice(at, at + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return red * 0.2126 + green * 0.7152 + blue * 0.0722 >= 0.179 ? "#000000" : "#ffffff";
}

export function ResultTextFigure({ text, outline = false, onBounds, leader }: {
  leader?: [number, number];
  text: ResultTextContent; outline?: boolean; onBounds?: (size: { width: number; height: number }) => void;
})
{
  const [layout, setLayout] = useState<EquationLayout>();
  const scale = text.font.sizePoints * 4 / 33;
  const width = Math.max(12, (layout?.width ?? 0) * scale + 8);
  const height = Math.max(12, (layout?.height ?? 0) * scale + 8);
  const font = useMemo(() => text.background && text.font.color === null
    ? { ...text.font, color: contrastingInk(text.background) } : text.font, [text.background, text.font]);
  const color = font.color ?? "var(--text, currentColor)";
  useEffect(() => { onBounds?.({ width, height }); }, [width, height, onBounds]);
  const startX = leader && leader[0] > width / 2 ? width : 0;
  const startY = leader && leader[1] > height / 2 ? height : 0;
  return <g>
    {leader && !outline && <line data-result-text-leader pointerEvents="none" stroke={color}
      x1={startX} y1={startY}
      x2={leader[0]} y2={leader[1]} />}
    {leader && !outline && <path data-result-text-arrow pointerEvents="none" fill={color} d="M0 0 L-8 -3 L-8 3 Z"
      transform={'translate(' + leader.join(" ") + ') rotate(' + Math.atan2(leader[1] - startY, leader[0] - startX) * 180 / Math.PI + ')'} />}
    <rect data-result-text-frame width={width} height={height} rx="1" fill={outline ? "transparent" : text.background ?? "transparent"}
      stroke={outline ? "var(--accent-bright)" : text.border ? color : "transparent"}
      strokeDasharray={outline ? "4 3" : text.dotted && text.border ? "1 2" : undefined} />
    <g transform={`translate(4 4) scale(${scale})`} opacity={outline ? 0 : undefined}>
      <EquationDrawing content={text.content} font={font} onLayout={setLayout} />
    </g>
  </g>;
}
