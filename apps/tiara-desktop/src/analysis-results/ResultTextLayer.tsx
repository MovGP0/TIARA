import { useCallback, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { EquationDrawing } from "../formatted-text/EquationDrawing";
import type { EquationLayout } from "../formatted-text/types";
import { Rsx } from "../instruments/Rsx";
import { ObjectMenu, type ObjectMenuPosition } from "../shared/ObjectMenu";
import type { ResultTextAnnotation, ResultTextContent, ResultTextPoint, ResultTextTools } from "./resultText";

interface Projection {
  x: (value: number) => number;
  y: (value: number) => number;
  dataAt?: (x: number, y: number) => ResultTextPoint;
}

type Message = { FocusEvent: number } | { EditCommand: number } | { RemoveCommand: number }
  | { ChooseCommand: number } | { PlaceCommand: ResultTextPoint }
  | { MoveCommand: { id: number; point: ResultTextPoint } }
  | { MenuCommand: { id: number; point: ResultTextPoint | null } };
type Bounds = Pick<EquationLayout, "width" | "height">;

function MeasuredEquation({ name, text, report }: {
  name: string; text: ResultTextContent; report: (name: string, layout?: EquationLayout) => void;
}) {
  const onLayout = useCallback((layout?: EquationLayout) => report(name, layout), [name, report]);
  return <EquationDrawing font={text.font} content={text.content} onLayout={onLayout} />;
}

export function ResultTextLayer({ annotations, width, height, tools, projection }: {
  projection?: Projection;
  annotations: readonly ResultTextAnnotation[];
  width: number;
  height: number;
  tools?: ResultTextTools;
})
{
  const host = useRef<SVGGElement>(null);
  const [menu, setMenu] = useState<(ObjectMenuPosition & { annotation: ResultTextAnnotation }) | null>(null);
  const [sizes, setSizes] = useState<Record<string, Bounds>>({});
  const report = useCallback((name: string, layout?: EquationLayout) => {
    const { width, height } = layout ?? { width: 0, height: 0 };
    setSizes(previous => previous[name]?.width === width && previous[name]?.height === height
      ? previous : { ...previous, [name]: { width, height } });
  }, []);
  const slots: Record<string, ReactNode> = {};
  function figure(name: string, text: ResultTextContent, outline = false) {
    slots[name] = <MeasuredEquation name={name} text={text} report={report} />;
    return { ...sizes[name], background: text.background, border: text.border, dotted: text.dotted,
      size: text.font.sizePoints, color: text.font.color, outline };
  }
  function coordinates([x, y]: ResultTextPoint): ResultTextPoint | undefined {
    if (!projection) { return; }
    const px = projection.x(x); const py = projection.y(y);
    return Number.isFinite(px) && Number.isFinite(py) ? [px / width, py / height] : undefined;
  }
  const visible = new Map<number, ResultTextAnnotation>();
  const items = annotations.flatMap(item => {
    const position = item.curvePosition ? coordinates(item.position) : item.position;
    if (!position) { return []; }
    visible.set(item.id, { ...item, position });
    return [{ id: item.id, body: item.body, position, end: item.pointTo && coordinates(item.pointTo),
      figure: figure(String(item.id), item) }];
  });
  const pending = tools?.pending && figure("preview", tools.pending, true);
  const mode = !tools ? "Static" : !tools.pointer ? "Edit" : tools.pointer.id === undefined ? "Choose" : "Attach";
  function dispatch(message: Message) {
    if (!tools) { return; }
    if ("PlaceCommand" in message) { tools.place(message.PlaceCommand); }
    else if ("ChooseCommand" in message) { tools.pointer?.choose(message.ChooseCommand); }
    else if ("RemoveCommand" in message) { tools.remove(message.RemoveCommand); }
    else if ("EditCommand" in message) {
      const item = visible.get(message.EditCommand);
      if (item) { tools.edit(item); }
    } else if ("MoveCommand" in message) {
      const { id, point } = message.MoveCommand;
      const position = visible.get(id)?.curvePosition
        ? projection?.dataAt?.(point[0] * width, point[1] * height) : point;
      if (position?.every(Number.isFinite)) { tools.move(id, position); }
    } else {
      const id = "FocusEvent" in message ? message.FocusEvent : message.MenuCommand.id;
      const source = host.current?.querySelector<SVGGElement>(`[data-text-id="${id}"]`);
      const annotation = visible.get(id);
      if (!source || !annotation) { return; }
      if ("FocusEvent" in message) { source.focus(); return; }
      const { right, top } = source.getBoundingClientRect();
      const [x, y] = message.MenuCommand.point ?? [right, top];
      setMenu({ annotation, source, x, y });
    }
  }
  const window = menu?.source.closest(".results-window");
  return <g ref={host}>
    <Rsx<Message> svg view="ResultTextLayer" send={dispatch} snapshot={{ items, width, height, mode, pending }} slots={slots} />
    {window && menu && tools && createPortal(<ObjectMenu label="Text actions" position={menu}
      onClose={() => setMenu(null)} actions={[
        { label: "Properties...", run: () => tools.edit(menu.annotation) },
        { label: "Delete", run: () => tools.remove(menu.annotation.id) },
      ]} />, window)}
  </g>;
}
