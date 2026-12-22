import { useState } from "react";
import { changeResultDrawingPen, helpResultDrawingPen } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { PenFields } from "./PresentationDialogs";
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
  const [draft, setDraft] = useState(pen);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  return <Dialog title={`${drawingName[kind]} properties`} busy={busy} error={error} helpAvailable={helpAvailable}
    onHelp={() => { void helpResultDrawingPen().catch((reason) => setError(String(reason))); }} onCancel={onCancel} onSubmit={() =>
    {
      setBusy(true); setError("");
      void changeResultDrawingPen(kind, draft).then(onAccept).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
    }}>
    <PenFields pen={draft} colorIndex={0} onChange={(change) => { setDraft({ ...draft, ...change }); setError(""); }} />
  </Dialog>;
}
