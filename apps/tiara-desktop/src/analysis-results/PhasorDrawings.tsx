import { useMemo, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { Rsx } from "../instruments/Rsx";
import { ObjectMenu, type ObjectMenuPosition } from "../shared/ObjectMenu";
import { DrawingPropertiesDialog } from "./DrawingPropertiesDialog";
import { asShape, vertices } from "./curveDrawing";
import type { DrawingKind, PlotPen } from "./presentation";
import type { VectorPoint } from "./phasorGeometry";
import type { ResultSession } from "./resultPlot";

export interface DrawingTool { kind: DrawingKind; pen: PlotPen }

type DrawingAction =
  | { type: "start" | "reject" | "finish" }
  | { type: "insert"; anchor: number | null; points: VectorPoint[] }
  | { type: "write"; id: number; points: VectorPoint[] }
  | { type: "move"; id: number; points: VectorPoint[]; vertex: number | null }
  | { type: "delete"; id: number }
  | { type: "pen"; id: number; pen: PlotPen };

type DrawingCommand = DrawingAction
  | { type: "edit"; id: number }
  | { type: "focus"; id: number }
  | { type: "blur"; id: number }
  | { type: "menu"; id: number; point: VectorPoint | null };

type Plane =
  | { type: "curve"; anchor?: number; free: boolean }
  | { type: "phasor"; width: number; height: number; scale: number; step: number; labelsArmed: boolean };

let nextTool = 0;

export function DrawingLayer({ items, tool, plane, host, helpAvailable, action }: {
  items: (DrawingTool & { id: number; key: number; points: readonly VectorPoint[] })[];
  tool?: DrawingTool;
  plane: Plane;
  host: () => HTMLElement | null;
  helpAvailable: boolean;
  action: (command: DrawingAction) => void;
}) {
  const root = useRef<SVGGElement>(null);
  const [editing, edit] = useState<number>();
  const [menu, setMenu] = useState<ObjectMenuPosition & { id: number }>();
  const selected = items.find(item => item.id === editing);
  const portal = menu || selected ? host() : null;
  // Reselecting the same tool starts a fresh placement.
  const epoch = useMemo(() => ++nextTool, [tool]);

  function dispatch(command: DrawingCommand) {
    switch (command.type) {
      case "edit": return edit(command.id);
      case "focus":
      case "blur":
      case "menu": {
        const source = root.current?.querySelector<SVGGElement>(`[data-drawing-id="${command.id}"]`);
        if (!source) return;
        if (command.type === "focus") return source.focus();
        if (command.type === "blur") return source.blur();
        const rect = source.getBoundingClientRect();
        const [x, y] = command.point ?? [rect.right, rect.top];
        return setMenu({ id: command.id, source, x, y });
      }
      default: return action(command);
    }
  }

  return <g ref={root}>
    <Rsx svg key={epoch} view="ResultDrawings" snapshot={{ items, plane, tool }} send={dispatch} />
    {portal && menu && createPortal(<ObjectMenu label="Annotation actions" position={menu}
      onClose={() => setMenu(undefined)} actions={[
        { label: "Properties...", run: () => edit(menu.id) },
        { label: "Delete", run: () => action({ type: "delete", id: menu.id }) },
      ]} />, portal)}
    {portal && selected && createPortal(<DrawingPropertiesDialog kind={selected.kind} pen={selected.pen}
      helpAvailable={helpAvailable} onCancel={() => edit(undefined)} onAccept={pen => {
        action({ type: "pen", id: selected.id, pen });
        edit(undefined);
      }} />, portal)}
  </g>;
}

export function PhasorDrawings({ width, height, session, tool, labelsArmed, scale, modelUnitsPerPixel, host, helpAvailable, finish }: {
  width: number;
  height: number;
  session: ResultSession;
  tool?: DrawingTool;
  labelsArmed: boolean;
  scale: number;
  modelUnitsPerPixel: number;
  host: () => HTMLElement | null;
  helpAvailable: boolean;
  finish?: () => void;
})
{
  const { drawings } = useSyncExternalStore(session.subscribe, session.getPhasor);
  const items = Object.entries(drawings).flatMap(([key, drawing]) => drawing ? [{
    id: Number(key), key: Number(key), kind: drawing.kind, pen: drawing.pen, points: vertices(drawing),
  }] : []);
  return <DrawingLayer items={items} tool={tool} host={host} helpAvailable={helpAvailable}
    plane={{ type: "phasor", width, height, scale, step: modelUnitsPerPixel, labelsArmed }}
    action={command => {
      if (command.type === "finish") return finish?.();
      if (!("id" in command)) return;
      const latest = session.getPhasor();
      const next = { ...latest.drawings };
      const current = next[command.id];
      if (command.type === "delete") delete next[command.id];
      else if (command.type === "write" && tool) next[command.id] = asShape(tool.kind, tool.pen, command.points);
      else if (command.type === "move" && current) next[command.id] = asShape(current.kind, current.pen, command.points);
      else if (command.type === "pen" && current) next[command.id] = { ...current, pen: command.pen };
      else return;
      session.updatePhasor({ ...latest, drawings: next });
    }} />;
}
