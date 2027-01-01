import { useEffect, useMemo, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout } from "../formatted-text/types";
import type { ResultTextContent } from "./resultText";

type Frame = { width: number; height: number; ink: string | null };

export function ResultTextFigure({ text, outline = false, onBounds, leader }: {
  leader?: [number, number];
  text: ResultTextContent; outline?: boolean; onBounds?: (size: { width: number; height: number }) => void;
})
{
  const [layout, setLayout] = useState<EquationLayout>();
  const [frame, setFrame] = useState<Frame>();
  const font = useMemo(() => frame?.ink ? { ...text.font, color: frame.ink } : text.font,
    [text.font, frame?.ink]);
  useEffect(() => {
    if (frame) { onBounds?.({ width: frame.width, height: frame.height }); }
  }, [frame, onBounds]);
  return <Rsx<{ FrameEvent: Frame }> svg view="ResultTextFigure" snapshot={{
    background: text.background, border: text.border, dotted: text.dotted, size: text.font.sizePoints,
    color: text.font.color, width: layout?.width, height: layout?.height, outline, leader,
  }} send={message => setFrame(message.FrameEvent)}
    slots={{ equation: <EquationDrawing content={text.content} font={font} onLayout={setLayout} /> }} />;
}
