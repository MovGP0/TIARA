import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { GRID } from "./geometry";
import { orientPoint } from "./symbolGeometry";
import type { NativePrimitive, Part, PartSymbol } from "./types";
import { symbolPaint } from "./symbolPaint";

type Text = Extract<NativePrimitive, { type: "text" }>;
interface Metrics { width: number; height: number; bars: { from: number; to: number }[] }

const fonts = new Map<string, Promise<boolean>>();
function installedFont(name: string): Promise<boolean>
{
  let result = fonts.get(name);
  if (!result)
  {
    // A local FontFace load rejects when the requested face is absent. A CSS
    // font check alone accepts a fallback and cannot establish availability.
    result = new FontFace("tiara-font-probe", `local(${JSON.stringify(name)})`).load().then(() => true, () => false);
    fonts.set(name, result);
  }
  return result;
}

export function roundedHalf(value: number, unit: number): number
{
  const native = value / unit;
  const floor = Math.floor(native);
  const rounded = native - floor === 0.5 ? floor % 2 === 0 ? floor : floor + 1 : Math.round(native);
  return Math.trunc(rounded / 2) * unit;
}

function Glyph({ text, part, onLayout }: { text: Text; part: Part; onLayout?: () => void })
{
  const ref = useRef<SVGTextElement>(null);
  const [metrics, setMetrics] = useState<Metrics | null>(null);
  const [font, setFont] = useState<{ name: string; available: boolean } | null>(null);
  useEffect(() =>
  {
    let active = true;
    void installedFont(text.font).then((available) => { if (active) { setFont({ name: text.font, available }); } });
    return () => { active = false; };
  }, [text.font]);
  const available = font?.name === text.font ? font.available : null;
  useLayoutEffect(() =>
  {
    const element = ref.current;
    if (!element || !available) { return; }
    const box = element.getBBox();
    const next = { width: element.getComputedTextLength(), height: box.height,
      bars: text.overbars.map((bar) => ({
        from: element.getSubStringLength(0, bar.start), to: element.getSubStringLength(0, bar.end),
      })) };
    setMetrics((previous) => JSON.stringify(previous) === JSON.stringify(next) ? previous : next);
  }, [text, available]);
  useLayoutEffect(() => { onLayout?.(); }, [metrics, available, text, part.rotation, part.mirrored, onLayout]);
  const half = metrics ? { x: roundedHalf(metrics.width / GRID, text.metricUnit), y: roundedHalf(metrics.height / GRID, text.metricUnit) } : { x: 0, y: 0 };
  const center = orientPoint(part, { x: text.at.x + (text.rightCenter === true ? -half.x : half.x),
    y: text.at.y + (text.rightCenter === undefined ? half.y : 0) });
  const at = { x: (center.x - half.x) * GRID, y: (center.y - half.y) * GRID };
  const color = symbolPaint(text.color);
  if (available === false)
  {
    const anchor = orientPoint(part, text.at);
    return <text data-native-text-error x={anchor.x * GRID} y={anchor.y * GRID} fontSize="10">{`Native text font ${text.font} is not installed.`}</text>;
  }
  return <g data-native-text-layer>
    <text ref={ref} data-native-text x={at.x} y={at.y} dominantBaseline="text-before-edge"
      visibility={metrics && available ? "visible" : "hidden"}
      style={{ fill: color, fontFamily: JSON.stringify(text.font), fontSize: text.emSize * GRID,
        fontWeight: text.bold ? 700 : 300, fontStyle: text.italic ? "italic" : "normal" }}>{text.text}</text>
    {metrics?.bars.map((bar, index) => <line key={index} data-native-overbar x1={at.x + bar.from} x2={at.x + bar.to}
      y1={at.y} y2={at.y} stroke={color} strokeWidth="1" vectorEffect="non-scaling-stroke" />)}
  </g>;
}

export function NativeTexts({ symbol, part, onLayout }: { symbol?: PartSymbol; part: Part; onLayout?: () => void })
{
  return <>{symbol?.primitives.map((primitive, index) => primitive.type === "text"
    ? <Glyph key={index} text={primitive} part={part} onLayout={onLayout} /> : null)}</>;
}
