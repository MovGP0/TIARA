import { useMemo, useRef, useState } from "react";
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
  const ordered = useMemo(() => [...entries].sort((a, b) =>
    Number(b.interrupted) - Number(a.interrupted) || b.savedAt - a.savedAt), [entries]);
  const [selected, setSelected] = useState(ordered[0]?.id);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const recovering = useRef(false);
  const current = ordered.find(entry => entry.id === selected) ?? ordered[0];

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
    {current ? <>
      <p>{ordered[0].interrupted && "TIARA found work from an interrupted session. "}
        Choose a copy to open. The original stays unchanged. Use <strong>Save As</strong> to keep the recovered document.</p>
      <div className="recovery-list" role="radiogroup" aria-label="Autosave history">
        {ordered.map(entry => <label key={entry.id}>
          <input type="radio" name="autosave-copy" checked={entry.id === current.id}
            onChange={() => { setSelected(entry.id); setError(""); }} />
          <span>
            <span className="recovery-heading"><strong>{entry.name}</strong>
              <time>{timestamp.format(entry.savedAt)}</time>
            </span>
            <span className="recovery-source">{entry.source}</span>
            <span className="recovery-kind">{entry.kind === "board" ? "PCB board" : "Schematic"}
              {entry.interrupted && <b>Interrupted session</b>}
            </span>
          </span>
        </label>)}
      </div>
    </> : <p>No autosave copies are available. Save a schematic or board with a name other than Noname. You can set the autosave interval in Editor Options.</p>}
  </Dialog>;
}
