import { useState } from "react";
import { Dialog } from "./shared/Dialog";
import type { SheetNote } from "./types";

export function canSetMarkerLabel(note: SheetNote)
{
  return !!note.marker && !note.nativeCaptionAbsent && !note.nativeText && !note.purpose && note.textFormat !== "Tina" &&
    (note.kind === "Input" ? note.marker.subtype === -1 : note.kind === "Output" && note.marker.subtype >= 0);
}

interface Props
{
  previous: SheetNote;
  busy: boolean;
  helpAvailable: boolean;
  onSubmit: (label: string) => Promise<void>;
  onCancel: () => void;
  onHelp: () => void;
}

export function MarkerLabelDialog({ previous, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [label, setLabel] = useState(previous.text);
  const [error, setError] = useState("");
  return <Dialog title="Set Label" busy={busy} error={error} onCancel={onCancel} helpAvailable={helpAvailable} onHelp={onHelp}
    onSubmit={() => { void onSubmit(label).catch((reason) => setError(String(reason))); }}>
    <label className="dialog-field">Label<input value={label} onChange={(event) =>
    {
      setLabel(event.target.value); setError("");
    }} /></label>
  </Dialog>;
}
