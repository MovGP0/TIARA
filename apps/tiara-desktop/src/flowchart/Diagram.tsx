import { useId } from "react";
import { Rsx } from "../instruments/Rsx";
import type { BlockSpec, FlowAction, FlowBlock, FlowView } from "./bridge";
import { caption, description, names } from "./blocks";

interface Props {
  view: FlowView;
  selected?: FlowBlock;
  select: (id?: number) => void;
  place: BlockSpec | null;
  locked: boolean;
  movable: boolean;
  run: (action: FlowAction) => void;
}

export function Diagram({ view, selected, select, place, locked, movable, run }: Props) {
  type DiagramCommand = { type: "select"; id: number | null } | { type: "add"; x: number; y: number }
    | Extract<FlowAction, { type: "move" | "delete" }>;
  const id = useId();
  return <Rsx<DiagramCommand> view="FlowDiagram" snapshot={{ id, selected: selected?.id, locked, movable,
    place: place && { kind: place.kind, name: names[place.kind] }, connections: view.connections,
    blocks: view.blocks.map(block => ({ id: block.id, kind: block.kind, x: block.x, y: block.y,
      paths: block.paths, caption: caption(block), description: description(block), label: block.userLabel })) }}
    send={command => {
      if (command.type === "select") select(command.id ?? undefined);
      else if (command.type === "add") { if (place) run({ ...command, block: place }); }
      else run(command);
    }} />;
}
