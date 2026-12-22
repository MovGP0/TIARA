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

export function ResultTextFigure({ text, outline = false, onBounds }: {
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
  return <g>
    <rect data-result-text-frame width={width} height={height} rx="1" fill={outline ? "transparent" : text.background ?? "transparent"}
      stroke={outline ? "var(--accent-bright)" : text.border ? color : "transparent"}
      strokeDasharray={outline ? "4 3" : undefined} />
    <g transform={`translate(4 4) scale(${scale})`} opacity={outline ? 0 : undefined}>
      <EquationDrawing content={text.content} font={font} onLayout={setLayout} />
    </g>
  </g>;
}
