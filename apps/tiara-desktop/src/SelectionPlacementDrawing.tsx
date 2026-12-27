import { AnnotationDrawing } from "./AnnotationDrawing";
import { GRID } from "./geometry";
import { SchematicPicture } from "./SchematicPicture";
import { PartDrawing } from "./Symbol";
import { TitleBlockDrawing } from "./title-block/TitleBlock";
import { VirtualConnections } from "./virtual-connections/VirtualConnections";
import type { Point, SelectionPlacementPreview } from "./types";

export function SelectionPlacementDrawing({ selection, at, owner }: { selection: SelectionPlacementPreview; at: Point; owner?: string })
{
  const symbols = new Map(selection.symbols.map((symbol) => [symbol.id, symbol]));
  const equations = new Map(selection.formattedNotes?.map((note) => [note.id, note.content]));
  const x = (at.x - selection.anchor.x) * GRID;
  const y = (at.y - selection.anchor.y) * GRID;
  return <g transform={`translate(${x} ${y})`} data-schematic-placement opacity={0.72} pointerEvents="none" aria-hidden="true">
    {selection.pictures?.map((picture) => <SchematicPicture key={picture.id} pending selection={selection.id} picture={picture} owner={owner} />)}
    {selection.titleBlocks?.map((block) => <TitleBlockDrawing key={`title-block:${block.id}`} block={block} print />)}
    {selection.wires.map((wire) => <g key={wire.id} className={`wire${wire.kind === "Bus" ? " bus" : ""}`}>
      <line x1={wire.from.x * GRID} y1={wire.from.y * GRID} x2={wire.to.x * GRID} y2={wire.to.y * GRID} />
    </g>)}
    {selection.parts.map((part) => <PartDrawing key={part.id} part={part} selected={false}
      symbol={symbols.get(part.id)} native={symbols.get(part.id)?.class != null} />)}
    {[...selection.notes, ...selection.shapes].map((item) => <AnnotationDrawing key={item.id} item={item} selected={false} equation={equations.get(item.id)} />)}
    <VirtualConnections sheet={{ ...selection, selected: [] }} />
  </g>;
}
