import { useId, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { FootprintChange, FootprintRow } from "../types";
import "./footprint-name-editor.css";

interface Props
{
  rows: FootprintRow[];
  busy: boolean;
  renumber: { disabled: boolean; reason: string };
  helpAvailable: boolean;
  onHelp: () => void;
  onLocate: (ids: number[]) => void;
  onEdit: (changes?: FootprintChange[]) => Promise<void>;
  onClose: () => void;
}

type NameEvent =
  | { type: "Draft"; changes: FootprintChange[] }
  | { type: "Locate"; ids: number[] }
  | { type: "Error"; message: string };

export function FootprintNameEditor({ rows, busy, renumber, helpAvailable, onHelp, onLocate, onEdit, onClose }: Props)
{
  const [draft, setDraft] = useState<FootprintChange[]>([]);
  const [error, setError] = useState("");
  const hint = useId();
  const swap = useId();
  const scope = draft.length ? "Apply or discard footprint changes before renumbering." : renumber.reason;

  function send(event: NameEvent)
  {
    switch (event.type)
    {
      case "Locate": onLocate(event.ids); break;
      case "Draft": setDraft(event.changes); setError(""); break;
      case "Error": setError(event.message); break;
    }
  }

  async function submit(renumberNow: boolean)
  {
    setError("");
    try
    {
      if (renumberNow) { await onEdit(); return; }
      if (draft.length) { await onEdit(draft); }
      onClose();
    }
    catch (reason)
    {
      const message = String(reason);
      setError(message.includes("Invalid native package identity")
        ? "Invalid native package name. Use printable ASCII without parentheses or outer spaces. NOPCB and TIARA are reserved. Each name must fit its component record."
        : message);
    }
  }

  return <Dialog title="Footprint Name Editor" className="footprint-names" busy={busy}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="input:enabled"
    error={error} onSubmit={() => void submit(false)} onCancel={onClose}
    actions={<button type="button" disabled={busy || !!draft.length || renumber.disabled}
      title={scope} aria-describedby={hint}
      onClick={() => void submit(true)}>Renumber</button>}>
    <Rsx view="FootprintNameEditor" snapshot={{ rows, hint, swap, reason: scope }} send={send} />
  </Dialog>;
}
