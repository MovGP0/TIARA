import { useCallback, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { EquationDrawing } from "./formatted-text/EquationDrawing";
import type { EquationText } from "./formatted-text/types";
import { GRID } from "./geometry";
import { ShapeBody } from "./ShapeBody";
import { annotationTextLines } from "./annotationText";
import { AnnotationPopup } from "./AnnotationPopup";
import { annotationScale, styledEquation, textColor, textFont } from "./insert-text/appearance";
import type { Bounds, Point, SheetNote, SheetShape } from "./types";

export interface AnnotationMeasurement { source: SheetNote | SheetShape; bounds: Bounds }
export type OnAnnotationBounds = (id: number, measurement: AnnotationMeasurement) => void;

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

export function AnnotationDrawing({ item, selected, onBounds, equation, onPending, onLink, interactive = false, outsideGroup }: { item: SheetNote | SheetShape; selected: boolean; interactive?: boolean; outsideGroup?: boolean;
  onBounds?: OnAnnotationBounds; equation?: EquationText; onPending?: () => void; onLink?: (destination: string) => void })
{
  const ref = useRef<SVGGElement>(null);
  const content = useRef<SVGGElement>(null);
  const note = "text" in item ? item : undefined;
  const native = note?.nativeText;
  const appearance = note?.appearance;
  const properties = appearance?.properties ?? native;
  const paint = appearance ? appearance.background : native?.background;
  const background = paint == null ? null : textColor(paint) ?? "var(--sheet)";
  const border = appearance?.border ?? (native?.border ? native.borderStyle === "dotted" ? "dotted" : "solid" : "none");
  const framed = background !== null || border !== "none";
  const popup = appearance?.popup ?? native?.mode === 3;
  const [anchor, setAnchor] = useState<SVGGElement>();
  const dismiss = useCallback(() => setAnchor(undefined), []);
  const tooltip = useId();
  const mayExpand = popup && interactive;
  useLayoutEffect(dismiss, [dismiss, item, mayExpand]);
  const [frame, setFrame] = useState<{ x: number; y: number; width: number; height: number }>();
  const font = useMemo(() => textFont(properties, paint), [properties, paint]);
  const full = useMemo(() => equation && styledEquation(equation, properties), [equation, properties]);
  // Mode 3 shows only the first line and a continuation marker on the sheet.
  // Keep the full equation tree intact for the popup and editor.
  const summary = useMemo<EquationText | undefined>(() => popup && full && full.lines.length > 1
    ? { ...full, lines: [full.lines[0], [{ type: "text", value: "..." }]] } : full, [popup, full]);
  const report = useCallback(() =>
  {
    if (ref.current?.querySelector('[data-equation-text][visibility="hidden"]'))
    {
      return;
    }
    if (framed)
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
  }, [item, onBounds, framed]);
  useLayoutEffect(report, [report, selected, frame]);
  if ("text" in item)
  {
    const script = item.purpose === "PythonScript";
    const reference = item.marker?.reference;
    const lines = reference && !item.text ? [item.kind === "Input" ? "IN" : "OUT"] : annotationTextLines(item);
    const [sx, sy] = native?.subGrid ?? [0, 0];
    const x = (item.at.x + sx / 8) * GRID;
    const y = (item.at.y + sy / 8) * GRID;
    const size = properties && properties.fontSize > 0 ? properties.fontSize : undefined;
    const styleFor = (highlight: boolean) => font && ({
      fontFamily: font.family, fontWeight: font.bold ? "bold" : "normal", fontStyle: font.italic ? "italic" : "normal",
      fontSize: size ? `${size}pt` : undefined, fill: highlight ? undefined : font.color ?? undefined,
      textDecoration: [font.underline ? "underline" : "", font.strikeout ? "line-through" : ""].join(" ").trim() || "none",
    });
    const draw = (expanded: boolean) =>
    {
      const source = expanded ? full : summary;
      const visible = !expanded && popup && lines.length > 1 ? [lines[0], "..."] : lines;
      const highlight = selected && !expanded;
      const left = expanded ? 0 : x;
      const top = expanded ? 0 : y;
      return item.textFormat === "Tina" && source ? <g transform={`translate(${left} ${top}) scale(${annotationScale(properties)})`}>
        <EquationDrawing content={source} font={font} selected={highlight} onPending={expanded ? undefined : onPending}
          onLayout={expanded ? undefined : report} onLink={expanded ? undefined : onLink} />
      </g> : visible.length ? <text x={left} y={top} dominantBaseline="hanging" style={{ whiteSpace: "pre", ...styleFor(highlight && !script) }} data-annotation-hit>
        {/* SVG skips empty spans. Keep a space so blank lines in code advance the baseline. */}
        {visible.map((line, index) => <tspan key={index} x={left} dy={index ? "1.25em" : 0}>{script && !line ? " " : line}</tspan>)}
      </text> : <rect x={left} y={top} width={GRID} height={GRID} fill="transparent" stroke="none" data-annotation-hit />;
    };
    return <g ref={ref} className={`sheet-annotation sheet-note ${selected ? "selected" : ""}`} data-note-id={item.id}
      data-outside-group={outsideGroup || undefined}
      data-popup-text={popup || undefined} tabIndex={mayExpand ? 0 : undefined} aria-describedby={anchor ? tooltip : undefined}
      onPointerEnter={mayExpand ? event => { if (!event.buttons) { setAnchor(event.currentTarget); } } : undefined}
      onFocus={mayExpand ? event => setAnchor(event.currentTarget) : undefined}
      onPointerDown={mayExpand ? dismiss : undefined} onPointerLeave={mayExpand ? dismiss : undefined} onBlur={mayExpand ? dismiss : undefined}
      data-equation-error={item.textFormat === "Tina" && !equation ? `Text ${item.id}: formatted text is unavailable. Check the document notices.` : undefined}>
      {reference && <>
        <MarkerSpan at={item.at} reference={reference} />
        <line data-annotation-hit x1={x} y1={y} x2={reference.x * GRID} y2={reference.y * GRID} stroke="transparent" strokeWidth={12} pointerEvents="stroke" />
      </>}
      {frame && framed && <rect x={frame.x - 3} y={frame.y - 3} width={frame.width + 6} height={frame.height + 6}
        fill={background ?? "none"} stroke={border === "none" ? "none" : selected ? undefined : font?.color ?? undefined}
        strokeDasharray={border === "dotted" ? "1 2" : undefined} data-native-text-frame />}
      {framed ? <g ref={content}>{draw(false)}</g> : draw(false)}
      {mayExpand && anchor && <AnnotationPopup id={tooltip} anchor={anchor} dismiss={dismiss}>{draw(true)}</AnnotationPopup>}
    </g>;
  }
  return <g ref={ref} className={`sheet-annotation sheet-shape ${selected ? "selected" : ""}`} data-shape-id={item.id}
    data-outside-group={outsideGroup || undefined}>
    <ShapeBody shape={item} hit />
  </g>;
}
