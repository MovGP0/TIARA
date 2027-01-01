import { changeResultDrawingPen, helpResultDrawingPen } from "../bridge";
import { PresentationEditor } from "./PresentationDialogs";
import type { DrawingKind, PlotPen } from "./presentation";

export const drawingName = { line: "Line", circle: "Circle" } satisfies Record<DrawingKind, string>;

export function DrawingPropertiesDialog({ kind, pen, helpAvailable, onAccept, onCancel }: {
  kind: DrawingKind;
  pen: PlotPen;
  helpAvailable: boolean;
  onAccept: (pen: PlotPen) => void;
  onCancel: () => void;
})
{
  return <PresentationEditor key={kind} title={`${drawingName[kind]} properties`} initial={pen}
    options={{ kind: "drawing" }} colorIndex={0} helpAvailable={helpAvailable}
    onHelp={helpResultDrawingPen} onCancel={onCancel}
    onSubmit={async value => onAccept(await changeResultDrawingPen(kind, value))} />;
}
