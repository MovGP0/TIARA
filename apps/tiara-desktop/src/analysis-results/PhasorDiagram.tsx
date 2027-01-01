import { useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { PointerEvent } from "react";
import type { PhasorDiagram as Diagram } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import type { ResultSession } from "./resultPlot";
import { vectorLabels, vectorStyle } from "./phasorGeometry";
import type { VectorLabelStyle, VectorPoint, VectorStyle } from "./phasorGeometry";
import type { DrawingKind } from "./presentation";
import { PhasorPropertiesDialog } from "./PhasorPropertiesDialog";
import { PhasorDrawings } from "./PhasorDrawings";
import type { DrawingTool } from "./PhasorDrawings";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import { ResultTextLayer } from "./ResultTextLayer";
import type { DiagramText } from "./resultText";

export function PhasorTable({ diagram, session }: { diagram: Diagram; session: ResultSession })
{
  const { styles } = useSyncExternalStore(session.subscribe, session.getPhasor);
  return <Rsx view="PhasorTable" snapshot={{ diagram, styles }} />;
}

export interface PhasorTools
{
  helpAvailable: boolean;
  autoLabel?: VectorLabelStyle;
  onLabelled?: () => void;
  drawing?: DrawingTool;
  armDrawing?: (kind: DrawingKind) => void;
  finishDrawing?: () => void;
}

type DiagramCommand =
  | { type: "projection"; width: number; height: number; scale: number }
  | { type: "offset"; index: number; offset: VectorPoint }
  | { type: "label" | "edit" | "focus"; index: number }
  | { type: "menu"; index: number | null; position: VectorPoint | null };

export function PhasorDiagram({ diagram, session, penWidth = 0, tools, text }: {
  diagram: Diagram; session: ResultSession; penWidth?: number; tools?: PhasorTools; text?: DiagramText;
})
{
  const { offsets, styles, labels, showAxes } = useSyncExternalStore(session.subscribe, session.getPhasor);
  const marker = useId();
  const host = useRef<HTMLDivElement>(null);
  const [pixels, setPixels] = useState(1);
  const [projection, setProjection] = useState<Extract<DiagramCommand, { type: "projection" }>>();
  const [editing, setEditing] = useState<number | null>(null);
  const [menu, setMenu] = useState<(ObjectMenuPosition & { index: number | null }) | null>(null);
  const canvas = () => host.current?.querySelector<SVGSVGElement>("svg.phasor-diagram");

  useLayoutEffect(() => {
    const node = canvas();
    if (!node) { return; }
    const measure = () => {
      const matrix = node.getScreenCTM();
      if (matrix && matrix.a > 0) { setPixels(matrix.a); }
    };
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, [projection]);

  function dispatch(command: DiagramCommand)
  {
    if (command.type === "projection") { return setProjection(command); }
    const { index } = command;
    const latest = session.getPhasor();
    if (command.type === "offset") {
      return session.updatePhasor({ ...latest, offsets: { ...latest.offsets, [command.index]: command.offset } });
    }
    if (command.type === "label") {
      if (tools?.autoLabel) {
        session.updatePhasor(vectorLabels(latest, diagram.vectors, [command.index], tools.autoLabel));
        tools.onLabelled?.();
      }
      return;
    }
    if (command.type === "edit") { return setEditing(index); }
    const svg = canvas();
    const source = index === null ? svg : svg?.querySelector<SVGGElement>(`[data-vector-index="${index}"]`);
    if (!source) { return; }
    if (command.type === "focus") { return source.focus(); }
    if (command.type === "menu") {
      const bounds = source.getBoundingClientRect();
      const [x, y] = command.position ?? [index === null ? bounds.left : bounds.right, bounds.top];
      setMenu({ source, index, x, y });
    }
  }

  function applyStyle(index: number, value: VectorStyle)
  {
    const latest = session.getPhasor();
    session.updatePhasor({ ...latest, styles: { ...latest.styles, [index]: value } });
    setEditing(null);
  }

  function layers({ width, height, scale }: NonNullable<typeof projection>)
  {
    function project([x, y]: VectorPoint): VectorPoint { return [width / 2 + x * scale, height / 2 - y * scale]; }
    function planePoint(event: PointerEvent<SVGElement>): VectorPoint | null {
      const matrix = canvas()?.getScreenCTM();
      if (!matrix) { return null; }
      const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
      return [(point.x - width / 2) / scale, (height / 2 - point.y) / scale];
    }
    return <>
      <PhasorDrawings width={width} height={height} session={session} tool={tools?.drawing} labelsArmed={!!tools?.autoLabel}
        project={project} pointFromEvent={planePoint} modelUnitsPerPixel={1 / (scale * pixels)}
        host={() => host.current?.querySelector("figure") ?? null} helpAvailable={!!tools?.helpAvailable} finish={tools?.finishDrawing} />
      {text && <ResultTextLayer {...text} width={width} height={height} />}
    </>;
  }

  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="PhasorDiagram" send={dispatch} snapshot={{
      diagram, offsets, styles, labels, showAxes, marker, penWidth, pixels, drawing: tools?.drawing?.kind,
      autoLabel: !!tools?.autoLabel, canvasTools: !!(tools?.armDrawing || text?.tools?.open),
    }} slots={{
      layers: projection && layers(projection),
      dialogs: <>
        {menu && <ObjectMenu label={menu.index === null ? "Diagram drawing tools" : "Vector actions"} position={menu}
          onClose={() => setMenu(null)} actions={menu.index !== null
            ? [{ label: "Properties...", run: () => setEditing(menu.index) }]
            : [
              ...(tools?.armDrawing ? [{ label: "Line", run: () => tools.armDrawing?.("line") },
                { label: "Circle", run: () => tools.armDrawing?.("circle") }] : []),
              ...(text?.tools?.open ? [{ label: "Text...", run: text.tools.open }] : []),
            ]} />}
        {editing !== null && <PhasorPropertiesDialog index={editing}
          presentation={styles[editing] ?? vectorStyle(diagram.vectors[editing], penWidth)}
          names={diagram.vectors.map((vector, index) => styles[index]?.name ?? vector.name)}
          helpAvailable={!!tools?.helpAvailable} onCancel={() => setEditing(null)} onSubmit={value => applyStyle(editing, value)} />}
      </>,
    }} />
  </div>;
}
