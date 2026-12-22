import { useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import { EquationDrawing } from "./formatted-text/EquationDrawing";
import type { EquationText } from "./formatted-text/types";
import { GRID } from "./geometry";
import { annotationTextLines } from "./annotationText";
import type { Bounds, Point, SheetNote, SheetShape } from "./types";

export interface AnnotationMeasurement { source: SheetNote | SheetShape; bounds: Bounds }
export type OnAnnotationBounds = (id: number, measurement: AnnotationMeasurement) => void;

function textColor(value: number): string | null
{
  if ((value >>> 24) !== 0) { return null; }
  return `rgb(${value & 255}, ${(value >>> 8) & 255}, ${(value >>> 16) & 255})`;
}

export function MarkerSpan({ at, reference }: { at: Point; reference: Point })
{
  const x = at.x * GRID, y = at.y * GRID;
  const rx = reference.x * GRID, ry = reference.y * GRID;
  return <>
    <line data-marker-span x1={x} y1={y} x2={rx} y2={ry} strokeDasharray="4 3" />
    <circle cx={x} cy={y} r={3} />
    <circle cx={rx} cy={ry} r={2} />
  </>;
}

export function AnnotationDrawing({ item, selected, onBounds, equation, onPending, onLink }: { item: SheetNote | SheetShape; selected: boolean;
  onBounds?: OnAnnotationBounds; equation?: EquationText; onPending?: () => void; onLink?: (destination: string) => void })
{
  const ref = useRef<SVGGElement>(null);
  const content = useRef<SVGGElement>(null);
  const native = "text" in item ? item.nativeText : undefined;
  const background = native?.background == null ? null : textColor(native.background) ?? "var(--sheet)";
  const border = native?.border === true;
  const [frame, setFrame] = useState<{ x: number; y: number; width: number; height: number }>();
  const font = useMemo(() => native && ({
    family: native.fontFamily,
    bold: (native.fontStyle & 1) !== 0,
    italic: (native.fontStyle & 2) !== 0,
    underline: (native.fontStyle & 4) !== 0,
    strikeout: (native.fontStyle & 8) !== 0,
    color: textColor(native.fontColor),
  }), [native]);
  const report = useCallback(() =>
  {
    if (ref.current?.querySelector('[data-equation-text][visibility="hidden"]'))
    {
      return;
    }
    if (background || border)
    {
      const box = content.current?.getBBox();
      if (box)
      {
        const { x, y, width, height } = box;
        setFrame((old) => old?.x === x && old.y === y && old.width === width && old.height === height
          ? old : { x, y, width, height });
      }
    }
    const box = ref.current?.getBBox();
    if (box)
    {
      onBounds?.(item.id, { source: item, bounds: { left: box.x / GRID, top: box.y / GRID,
        right: (box.x + box.width) / GRID, bottom: (box.y + box.height) / GRID } });
    }
  }, [item, onBounds, background, border]);
  useLayoutEffect(report, [report, selected, frame]);
  if ("text" in item)
  {
    const reference = item.marker?.reference;
    const lines = reference && !item.text ? [item.kind === "Input" ? "IN" : "OUT"] : annotationTextLines(item);
    const [sx, sy] = native?.subGrid ?? [0, 0];
    const x = (item.at.x + sx / 8) * GRID;
    const y = (item.at.y + sy / 8) * GRID;
    const size = native && native.fontSize > 0 ? native.fontSize : undefined;
    const textStyle = font && {
      fontFamily: font.family, fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal",
      fontSize: size ? `${size}pt` : undefined, fill: selected ? undefined : font.color ?? undefined,
      textDecoration: [font.underline ? "underline" : "", font.strikeout ? "line-through" : ""].join(" ").trim() || "none",
    };
    const formattedScale = size ? size * (4 / 3) / 11 : 1;
    const drawing = item.textFormat === "Tina" && equation ? <g transform={`translate(${x} ${y})${size ? ` scale(${formattedScale})` : ""}`}>
      <EquationDrawing content={equation} font={font} selected={selected} onPending={onPending} onLayout={report} onLink={onLink} />
    </g> : lines.length ? <text x={x} y={y} dominantBaseline="hanging" style={{ whiteSpace: "pre", ...textStyle }} data-annotation-hit>
      {lines.map((line, index) => <tspan key={index} x={x} dy={index ? "1.25em" : 0}>{line}</tspan>)}
    </text> : <rect x={x} y={y} width={GRID} height={GRID} fill="transparent" stroke="none" data-annotation-hit />;
    return <g ref={ref} className={`sheet-annotation sheet-note ${selected ? "selected" : ""}`} data-note-id={item.id}
      data-equation-error={item.textFormat === "Tina" && !equation ? `Text ${item.id}: formatted text is unavailable. Check the document notices.` : undefined}>
      {reference && <>
        <MarkerSpan at={item.at} reference={reference} />
        <line data-annotation-hit x1={x} y1={y} x2={reference.x * GRID} y2={reference.y * GRID} stroke="transparent" strokeWidth={12} pointerEvents="stroke" />
      </>}
      {frame && (background || border) && <rect x={frame.x - 1} y={frame.y - 1} width={frame.width + 2} height={frame.height + 2}
        fill={background ?? "none"} stroke={border ? undefined : "none"} data-native-text-frame />}
      {native ? <g ref={content}>{drawing}</g> : drawing}
    </g>;
  }
  const x = Math.min(item.from.x, item.to.x) * GRID;
  const y = Math.min(item.from.y, item.to.y) * GRID;
  const width = Math.abs(item.to.x - item.from.x) * GRID;
  const height = Math.abs(item.to.y - item.from.y) * GRID;
  const from = { x: item.from.x * GRID, y: item.from.y * GRID };
  const to = { x: item.to.x * GRID, y: item.to.y * GRID };
  function path()
  {
    let result = `M${from.x} ${from.y} L${to.x} ${to.y}`;
    const length = Math.hypot(to.x - from.x, to.y - from.y);
    if (item.kind === "ArrowLinear" && length)
    {
      const dx = (to.x - from.x) / length;
      const dy = (to.y - from.y) / length;
      const head = Math.min(8, length);
      result += ` M${to.x - dx * head - dy * head / 2} ${to.y - dy * head + dx * head / 2} L${to.x} ${to.y} L${to.x - dx * head + dy * head / 2} ${to.y - dy * head - dx * head / 2}`;
    }
    return result;
  }
  return <g ref={ref} className={`sheet-annotation sheet-shape ${selected ? "selected" : ""}`} data-shape-id={item.id}>
    {item.kind === "Rectangle" ? <><rect data-shape-body x={x} y={y} width={width} height={height} /><rect data-annotation-hit x={x} y={y} width={width} height={height} /></>
      : item.kind === "Ellipse" ? <><ellipse data-shape-body cx={x + width / 2} cy={y + height / 2} rx={width / 2} ry={height / 2} /><ellipse data-annotation-hit cx={x + width / 2} cy={y + height / 2} rx={width / 2} ry={height / 2} /></>
      : ["Line", "ArrowLinear"].includes(item.kind) ? <><path data-shape-body d={path()} /><path data-annotation-hit d={path()} /></>
      : <text x={x} y={y} dominantBaseline="hanging" data-annotation-hit>Unsupported {item.kind} geometry</text>}
  </g>;
}
