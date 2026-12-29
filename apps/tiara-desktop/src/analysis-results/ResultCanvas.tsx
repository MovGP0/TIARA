import { useEffect, useId, useRef, useState } from "react";
import type { PointerEvent } from "react";
import type { AnalysisPlot } from "../analysis";
import type { Cursor, PlotState, Range, ResultTool } from "./resultPlot";
import { curveRow } from "./resultPlot";
import { bindingColor, projectBinding } from "./plotBindings";
import type { PlotBinding, ProjectedBinding } from "./plotBindings";
import { bindingAxes } from "./BindingAxes";
import { inverse, validPoint } from "./axes";
import type { AxisKey } from "./axes";
import { PlotAxes } from "./PlotAxes";
import { SmithGrid } from "./SmithGrid";
import { CurvePath } from "./CurvePath";
import { curveStyle } from "./presentation";
import { HarmonicStems, stemBaseline } from "./HarmonicStems";
import { ResultPointer } from "./ResultPointer";
import { CursorMarker } from "./CursorMarker";
import { cursorExtremum } from "./cursorExtrema";
import { CurveDrawings } from "./CurveDrawings";
import type { CurveDrawingTools } from "./CurveDrawings";
import { SavedFigures } from "./SavedFigures";
import { ResultTextLayer } from "./ResultTextLayer";
import type { DiagramText } from "./resultText";

interface Props
{
  plot: AnalysisPlot; state: PlotState; tool: ResultTool; axes: boolean; grid: boolean;
  onPick: (cursor: Cursor | null) => void; onZoom: (range: Range) => void; onCancelZoom: () => void; onProperties: () => void;
  onAxisProperties: (key: AxisKey) => void;
  onDeleteCursor?: (kind: "a" | "b") => void;
  onMoveCursor?: (kind: "a" | "b", position: Cursor) => void;
  onAnnotateCursor?: (kind: "a" | "b", position: Cursor) => void;
  bindingIndex?: number;
  overlays?: readonly PlotBinding[];
  onActivateBinding?: (index: number, key?: AxisKey) => void;
  drawings?: CurveDrawingTools;
  text?: DiagramText;
  playbackTime?: number;
  row?: number;
}

export function ResultCanvas({ groups, onRow, ...props }: Props & { groups?: number[][]; onRow: (row: number) => void })
{
  if (!groups || groups.length < 2) { return <PlotCanvas {...props} />; }
  const { plot, state, text } = props;
  return <div className="result-curve-stack">{groups.map((indexes, row) =>
  {
    const titles = indexes.map(i => state.styles[i]?.title ?? plot.curves[i].name).join(", ");
    return <section key={row} aria-label={titles} data-curve-row={row} onPointerDownCapture={() => onRow(row)} onFocusCapture={() => onRow(row)}>
      <h3>{titles}</h3>
      <PlotCanvas {...props} row={row} state={curveRow(state, indexes, row)} text={text && {
        annotations: text.annotations.filter(item => (item.row ?? 0) === row),
        tools: text.tools,
      }} />
    </section>;
  })}</div>;
}

// FUN_01ab4370 draws the full-height playhead only within the plot's
// inclusive horizontal bounds. Replacing the SVG node erases the prior line.
function PlaybackMarker({ x }: { x: number })
{
  if (!(x >= 78 && x <= 818)) { return null; }
  return <rect className="result-playback-position" data-result-playback-position x={x - 0.75} y="30" width="1.5" height="310" />;
}

function BindingCurves({ layer, active, colorOffset, activate }: {
  layer: ProjectedBinding; active: boolean; colorOffset: number; activate?: () => void;
})
{
  const { plot, state, range, x, y } = layer;
  const baseline = plot.harmonicStems ? stemBaseline(range, state.axes.y, 340, 310) : undefined;
  return <g data-result-binding={layer.index} data-binding-active={active}
    style={activate ? { cursor: "pointer" } : undefined}
    onPointerDown={activate && (event => event.stopPropagation())} onClick={activate}>
    {[...state.visible].map((index) =>
    {
      const style = state.styles[index] ?? curveStyle(plot.curves[index].name, state.birthWidth);
      const selected = active && state.selected.has(index);
      return <g key={index} className={`color-${(colorOffset + index) % 8}`} data-result-curve={index} style={{ color: style.color ?? undefined }}>
        <title>{style.title}</title>
        {baseline !== undefined
          ? <HarmonicStems points={plot.curves[index].points} axes={state.axes} x={x} y={y} baseline={baseline}
            style={style} selected={selected} />
          : <CurvePath points={plot.curves[index].points} axes={state.axes} style={style} x={x} y={y}
            box={[78, 30, 740, 310]} selected={selected} activate={!!activate} />}
      </g>;
    })}
  </g>;
}

function PlotCanvas({ plot, state, bindingIndex = -1, overlays = [], onActivateBinding, tool, axes, grid, onPick, onZoom, onCancelZoom, onProperties, onAxisProperties, onDeleteCursor, onMoveCursor, onAnnotateCursor, text, drawings, playbackTime, row = 0 }: Props)
{
  const clip = useId().replaceAll(":", "");
  const ref = useRef<SVGSVGElement>(null);
  const start = useRef<[number, number] | null>(null);
  const [rectangle, setRectangle] = useState<[[number, number], [number, number]] | null>(null);
  useEffect(() => { start.current = null; setRectangle(null); }, [tool]);
  const grouped = overlays.length > 0;
  const current = { plot, state, index: bindingIndex };
  const active = projectBinding(current, grouped);
  const bindings = [...overlays, current];
  const peers = overlays.map(binding => projectBinding(binding, true)).filter(peer => peer !== null);
  const layers = active ? [...peers, active] : peers;
  const layout = grouped ? bindingAxes(layers, bindingIndex, axes, grid, (index, key) =>
  {
    if (index === bindingIndex) { onAxisProperties(key); }
    else { onActivateBinding?.(index, key); }
  }) : undefined;
  const bounds = <defs><clipPath id={clip}><rect x="78" y="30" width="740" height="310" /></clipPath></defs>;
  const curves = layers.map(layer => <BindingCurves key={layer.index} layer={layer} active={layer === active}
    colorOffset={bindingColor(layer.index, 0, bindings)}
    activate={onActivateBinding && tool === "select" && layer !== active ? () => onActivateBinding(layer.index) : undefined} />);
  const peerNotes = peers.map(peer => <g key={peer.index} pointerEvents="none">
    <SavedFigures figures={peer.state.drawings ?? peer.plot.savedFigures} row={row}
      projection={{ x: peer.x, y: peer.y, visible: peer.state.visible }} />
    {peer.annotations?.length ? <ResultTextLayer annotations={peer.annotations} width={880} height={400} projection={peer} /> : null}
  </g>);
  const figures = state.drawings ?? plot.savedFigures;
  if (!active)
  {
    const freeFigures = row === 0 && figures?.some(figure => figure.anchor === undefined);
    // An empty or undefined active series must not hide valid peers.
    return peers.length || text?.annotations.length || freeFigures ? <svg className="result-canvas" data-result-canvas tabIndex={0} viewBox={layout?.viewBox ?? "0 0 880 400"} role="img" aria-label={`${plot.title} interactive plot`}>
      {peers.length > 0 && <>{bounds}{layout?.artwork}<g clipPath={`url(#${clip})`}>{curves}</g>{peerNotes}</>}
      <SavedFigures figures={figures} row={row} />
      {drawings && <CurveDrawings tools={drawings} figures={figures} row={row} visible={new Set()}
        x={v => v} y={v => v} dataAt={(x, y) => [x, y]} />}
      {text && <ResultTextLayer {...text} width={880} height={400} />}
    </svg> : <p className="result-no-data">No visible values are available in the supported plot range. Use the table.</p>;
  }
  const { range, x, y } = active;
  const [minX, maxX, minY, maxY] = range;
  const dataAt = (px: number, py: number): [number, number] => [
    inverse(minX + (px - 78) / 740 * (maxX - minX), state.axes.x),
    inverse(minY + (340 - py) / 310 * (maxY - minY), state.axes.y),
  ];
  const tools = text?.tools;
  const pointer = tools?.pointer;
  const source = pointer && text?.annotations.find(item => item.id === pointer.id);
  const anchor = tools?.pending?.cursor?.curve ?? [...state.selected].find(index => state.visible.has(index));
  const baseline = plot.harmonicStems ? stemBaseline(range, state.axes.y, 340, 310) : undefined;
  function at(event: PointerEvent): [number, number]
  {
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(ref.current!.getScreenCTM()!.inverse());
    return [Math.max(78, Math.min(818, point.x)), Math.max(30, Math.min(340, point.y))];
  }
  function pick(position: [number, number])
  {
    let closest: Cursor | null = null; let distance = Infinity;
    for (const curve of state.visible)
    {
      plot.curves[curve].points.forEach((point, sample) =>
      {
        if (!validPoint(point, state.axes)) { return; }
        const px = x(point[0]); const py = y(point[1]);
        const target = tool === "select" && baseline !== undefined
          ? Math.max(Math.min(py, baseline), Math.min(Math.max(py, baseline), position[1]))
          : py;
        if (px < 78 || px > 818 || target < 30 || target > 340) { return; }
        const delta = (px - position[0]) ** 2 + (target - position[1]) ** 2;
        if (delta < distance) { closest = { curve, sample }; distance = delta; }
      });
    }
    onPick(tool === "select" && distance > 144 ? null : closest);
  }
  return <svg ref={ref} className={`result-canvas tool-${tool}`} data-result-canvas tabIndex={0} viewBox={layout?.viewBox ?? "0 0 880 400"} role="img" aria-label={`${plot.title} interactive plot`}
    onDoubleClick={() => { if (tool === "select") { onProperties(); } }}
    onPointerDown={(event) =>
    {
      if (event.button !== 0 || tool === "pointer") { return; }
      event.preventDefault(); ref.current?.focus();
      const position = at(event);
      if (tool === "zoom") { start.current = position; setRectangle([position, position]); event.currentTarget.setPointerCapture(event.pointerId); }
      else { pick(position); }
    }} onPointerMove={(event) => { if (start.current) { setRectangle([start.current, at(event)]); } }}
    onPointerCancel={() => { start.current = null; setRectangle(null); onCancelZoom(); }}
    onPointerUp={(event) =>
    {
      const from = start.current; start.current = null; setRectangle(null);
      if (!from) { return; }
      const to = at(event);
      if (Math.abs(to[0] - from[0]) < 3 || Math.abs(to[1] - from[1]) < 3) { onCancelZoom(); return; }
      const left = Math.min(from[0], to[0]); const right = Math.max(from[0], to[0]);
      const top = Math.min(from[1], to[1]); const bottom = Math.max(from[1], to[1]);
      onZoom([minX + (left - 78) / 740 * (maxX - minX), minX + (right - 78) / 740 * (maxX - minX),
        minY + (340 - bottom) / 310 * (maxY - minY), minY + (340 - top) / 310 * (maxY - minY)]);
    }}>
    {bounds}
    {plot.smith ? <g clipPath={`url(#${clip})`}><SmithGrid x={x} y={y} axes={axes} grid={grid} /></g>
      : layout?.artwork ?? <PlotAxes plot={plot} visible={state.visible} axes={state.axes} range={range} box={[78, 30, 740, 310]} grid={grid} show={axes} wholeX={plot.harmonicStems} onEdit={onAxisProperties} />}
    <g clipPath={`url(#${clip})`}>
      {curves}
      {([state.a, state.b] as const).map((cursor, index) =>
      {
        if (!cursor || !state.visible.has(cursor.curve)) { return null; }
        const points = plot.curves[cursor.curve]?.points;
        const point = points?.[cursor.sample];
        const kind = index ? "b" : "a";
        return point && validPoint(point, state.axes) && <CursorMarker key={kind} kind={kind} className={`result-cursor cursor-${index}`}
          x={x(point[0])} top={30} bottom={340} remove={onDeleteCursor && (() => onDeleteCursor(kind))}
          annotate={onAnnotateCursor && (() => onAnnotateCursor(kind, cursor))}
          position={cursor} jump={onMoveCursor && ((scope, target) =>
          {
            const sample = cursorExtremum(points, state.axes, cursor.sample, scope, target);
            if (sample !== undefined && sample !== cursor.sample) { onMoveCursor(kind, { ...cursor, sample }); }
          })}>
          <path d={`M${x(point[0])} 30V340`} /><circle cx={x(point[0])} cy={y(point[1])} r="5" /><text x={x(point[0]) + 8} y={y(point[1]) - 8}>{index ? "B" : "A"}</text>
        </CursorMarker>;
      })}
      {playbackTime !== undefined && <PlaybackMarker x={x(playbackTime)} />}
    </g>
    {peerNotes}
    <SavedFigures figures={figures} row={row} projection={{ x, y, visible: state.visible }} />
    {drawings && <CurveDrawings tools={drawings} figures={figures} row={row} anchor={anchor} visible={state.visible}
      x={x} y={y} dataAt={dataAt} />}
    {rectangle && <rect className="result-zoom-box" x={Math.min(rectangle[0][0], rectangle[1][0])} y={Math.min(rectangle[0][1], rectangle[1][1])} width={Math.abs(rectangle[1][0] - rectangle[0][0])} height={Math.abs(rectangle[1][1] - rectangle[0][1])} />}
    {text && <ResultTextLayer {...text} width={880} height={400} projection={{ x, y, dataAt }}
      tools={tools && { ...tools, place: point => tools.place(
        anchor === undefined ? point : dataAt(point[0] * 880, point[1] * 400), row, anchor) }} />}
    {source && pointer && <ResultPointer label={source} plot={plot} state={state} x={x} y={y}
      dataAt={dataAt} baseline={baseline} attach={pointer.attach} />}
  </svg>;
}
