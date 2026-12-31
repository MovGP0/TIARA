import { useState } from "react";
import { Dialog } from "../shared/Dialog";

interface Props
{
  title?: string; frequency: string; busy: boolean; helpAvailable: boolean;
  onSubmit: (frequency: string) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function AcNodalDialog({ title = "AC Nodal Voltages", frequency, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(frequency);
  const [error, setError] = useState("");
  return <Dialog title={title} busy={busy} error={error} initialFocus="input" helpAvailable={helpAvailable}
    onSubmit={() => { void onSubmit(draft).then((why) => setError(why ?? "")); }} onCancel={onCancel} onHelp={onHelp}>
    <label className="dialog-field">Frequency [Hz]<input value={draft} maxLength={256} onChange={(event) =>
    {
      setDraft(event.target.value); setError("");
    }} /></label>
  </Dialog>;
}
