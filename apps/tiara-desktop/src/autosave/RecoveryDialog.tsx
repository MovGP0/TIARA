import { useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import "./recovery.css";

export interface RecoveryEntry
{
  id: string;
  name: string;
  source: string;
  kind: "schematic" | "board";
  savedAt: number;
  interrupted: boolean;
}

interface Props
{
  entries: RecoveryEntry[];
  onRecover: (entry: RecoveryEntry) => Promise<void>;
  onClose: () => void;
}

const timestamp = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "medium" });

export function RecoveryDialog({ entries, onRecover, onClose }: Props)
{
  const [selected, setSelected] = useState<string>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const recovering = useRef(false);
  const current = entries.find(entry => entry.id === selected);

  async function recover()
  {
    if (!current || recovering.current) { return; }
    recovering.current = true;
    setBusy(true);
    setError("");
    try { await onRecover(current); }
    catch (reason) { setError(String(reason)); }
    finally { recovering.current = false; setBusy(false); }
  }

  return <Dialog title="Recover autosave" className="recovery-dialog" busy={busy} error={error}
    helpAvailable={false} showHelp={false} initialFocus={current ? 'input:checked' : 'footer button'}
    submitLabel="Open copy" submitDisabled={!current} onSubmit={() => { void recover(); }} onCancel={onClose}>
    <Rsx<string> view="RecoveryHistory" snapshot={{ selected, entries: entries.map(entry => ({
      ...entry, timestamp: timestamp.format(entry.savedAt),
    })) }} send={id => { setSelected(id); setError(""); }} />
  </Dialog>;
}
