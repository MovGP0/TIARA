import { useState } from "react";
import { Rsx } from "./instruments/Rsx";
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
  const [sequence, submit] = useState(0);
  const [error, setError] = useState("");
  function send(command: "Clear" | { Submit: string }) {
    if (command === "Clear") setError("");
    else void onSubmit(command.Submit).catch(reason => setError(String(reason)));
  }
  return <Dialog title="Set Label" busy={busy} error={error} onCancel={onCancel} helpAvailable={helpAvailable} onHelp={onHelp}
    onSubmit={() => submit(value => value + 1)}>
    <Rsx key={previous.id} view="MarkerLabelDialog" snapshot={{ text: previous.text, sequence }} send={send} />
  </Dialog>;
}
