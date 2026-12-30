import { useState } from "react";
import { serialMonitor } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { Sequence } from "./types";

interface Props {
  session: string;
  initial: Sequence;
  onApply: (value: Sequence) => Promise<void>;
  onClose: () => void;
}

export function SequenceDialog({ session, initial, onApply, onClose }: Props)
{
  const [text, setText] = useState(initial.text);
  const [enabled, setEnabled] = useState(initial.enabled);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function run(load: boolean)
  {
    setError(""); setBusy(true);
    try {
      if (load) {
        const contents = await serialMonitor.load(session);
        if (contents !== null) { setText(contents); }
      } else {
        await onApply({ text, enabled });
        onClose();
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <Dialog title="Timed sequence" className="serial-sequence" initialFocus="textarea" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => void run(false)} onCancel={onClose}>
    <div className="serial-row">
      <label><input type="checkbox" checked={enabled} onChange={event => setEnabled(event.target.checked)} />Enable</label>
      <span className="toolbar-spacer" />
      <button type="button" onClick={() => void run(true)}>Load…</button>
      <button type="button" onClick={() => { setText(""); setError(""); }}>Clear</button>
    </div>
    <label>Sequence
      <textarea spellCheck={false} value={text} onChange={event => setText(event.target.value)}
        placeholder={'0m, "PING\\r"\n10m, 0x41, 0x0d'} />
    </label>
    <p>Start each line with the time in seconds (10m means 10 ms), then add quoted text or a list of bytes. Separate entries with commas.</p>
    <p>Save the sheet to keep this sequence, even when disabled. Enabled sequences run the next time you choose Connect with a TX input.</p>
    <p>The CR and LF options only affect manual sends.</p>
  </Dialog>;
}
