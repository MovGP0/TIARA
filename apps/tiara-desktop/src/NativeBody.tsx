import { drawingUnitNm, LibraryDrawing } from "./parts/LibraryDrawing";
import { GRID } from "./geometry";
import type { NativePrimitive, PartSymbol } from "./types";
import { symbolPaint } from "./symbolPaint";

type Shape = Extract<NativePrimitive, { type: "shape" }>;

function NativeShape({ shape }: { shape: Shape })
{
  const x = Math.min(shape.from.x, shape.to.x) * GRID;
  const y = Math.min(shape.from.y, shape.to.y) * GRID;
  const width = Math.abs(shape.to.x - shape.from.x) * GRID;
  const height = Math.abs(shape.to.y - shape.from.y) * GRID;
  const stroke = symbolPaint(shape.stroke);
  const fill = shape.fill ? symbolPaint(shape.fill) : "none";
  const pen = { stroke, fill, strokeWidth: shape.width > 0 ? shape.width * GRID : 1,
    vectorEffect: shape.width === 0 ? "non-scaling-stroke" as const : undefined };
  if (width === 0 || height === 0)
  {
    return <line data-native-degenerate x1={shape.from.x * GRID} y1={shape.from.y * GRID}
      x2={shape.to.x * GRID} y2={shape.to.y * GRID} {...pen} strokeLinecap="round" />;
  }
  if (shape.mode === "rectangle") { return <rect data-native-box x={x} y={y} width={width} height={height} {...pen} />; }
  if (shape.mode === "ellipse") { return <ellipse data-native-ellipse cx={x + width / 2} cy={y + height / 2} rx={width / 2} ry={height / 2} {...pen} />; }
  const sweep = (shape.to.x - shape.from.x) * (shape.to.y - shape.from.y) > 0 ? 1 : 0;
  const arc = `M${shape.from.x * GRID} ${shape.from.y * GRID}A${width} ${height} 0 0 ${sweep} ${shape.to.x * GRID} ${shape.to.y * GRID}`;
  return <g data-native-quarter-arc>
    {shape.fill && <path data-native-sector d={`${arc}L${shape.from.x * GRID} ${shape.to.y * GRID}Z`} fill={fill} stroke="none" />}
    <path data-native-arc d={arc} {...pen} fill="none" />
  </g>;
}

export function NativeBody({ symbol }: { symbol: PartSymbol })
{
  return <g data-symbol-body data-native-body data-native-class={symbol.class ?? "unknown"}>
    {symbol.primitives.map((primitive, index) =>
    {
      switch (primitive.type)
      {
        case "library": return <g key={index} data-library-unit={primitive.drawing.style}
          color="var(--symbol)" stroke="none" transform={`scale(${GRID * drawingUnitNm / primitive.drawing.grid_nm})`}>
          <LibraryDrawing pins={primitive.drawing.pins} artwork={primitive.drawing.artwork} />
        </g>;
        case "line": return <line key={index} data-native-line x1={primitive.from.x * GRID} y1={primitive.from.y * GRID}
          x2={primitive.to.x * GRID} y2={primitive.to.y * GRID} />;
        case "shape": return <NativeShape key={index} shape={primitive} />;
        case "text": return null;
        case "polyline": return <polyline key={index} data-native-polyline points={primitive.points.map((point) => `${point.x * GRID},${point.y * GRID}`).join(" ")} />;
        case "polygon": return <polygon key={index} data-native-polygon points={primitive.points.map((point) => `${point.x * GRID},${point.y * GRID}`).join(" ")}
          stroke={symbolPaint(primitive.stroke)} fill={primitive.fill ? symbolPaint(primitive.fill) : "none"}
          strokeWidth={primitive.width > 0 ? primitive.width * GRID : 1}
          vectorEffect={primitive.width === 0 ? "non-scaling-stroke" : undefined} />;
        case "picture": return <g key={index} data-native-picture stroke="none" shapeRendering="crispEdges"
          transform={`translate(${primitive.at.x * GRID} ${primitive.at.y * GRID}) scale(${primitive.pixelSize * GRID})`}>
          {primitive.runs.map((run) => <rect key={`${run.x}:${run.y}`} x={run.x} y={run.y} width={run.width} height={run.height}
            fill={primitive.monochrome ? "currentColor" : `rgb(${run.rgb.join(" ")})`}
            fillOpacity={primitive.monochrome ? 1 - run.rgb[0] / 255 : 1} />)}
        </g>;
      }
    })}
  </g>;
}
