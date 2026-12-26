import { useState } from "react";
import { pwlSignalOptions } from "../bridge";
import type { PwlOptions } from "../bridge";
import { Dialog } from "../shared/Dialog";

interface Props {
  initial: PwlOptions;
  repeat: string;
  onAccept: (text: string, repeat: string) => void;
  onCancel: () => void;
}

// UOpsDlg (011173b0, 01117480) has separate PWL and user-program pages.
// Mode 9 stores time and value scales in the source, periodicity on the table.
export function PwlOptionsDialog({ initial, repeat, onAccept, onCancel }: Props)
{
  const [time, setTime] = useState(initial.scales[0]);
  const [value, setValue] = useState(initial.scales[1]);
  const [periodic, setPeriodic] = useState(Number(repeat) > 0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function apply()
  {
    setBusy(true);
    setError("");
    try
    {
      const result = await pwlSignalOptions(initial.text, [time, value]);
      // Preserve the actual stored integer when the switch has not changed.
      onAccept(result.text, periodic === (Number(repeat) > 0) ? repeat : periodic ? "1" : "0");
    }
    catch (why) { setError(String(why)); setBusy(false); }
  }

  return <Dialog title="PWL Options" className="pwl-options" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => { void apply(); }} onCancel={onCancel}>
    <label className="dialog-field">Time scale factor
      <input value={time} onChange={(event) => setTime(event.target.value)} />
    </label>
    <label className="dialog-field">Value scale factor
      <input value={value} onChange={(event) => setValue(event.target.value)} />
    </label>
    <label className="pwl-repeat">
      <input type="checkbox" checked={initial.explicitRepeat || periodic} disabled={initial.explicitRepeat}
        onChange={(event) => setPeriodic(event.target.checked)} />
      Periodic
    </label>
    {initial.explicitRepeat && <p>REPEAT FOREVER controls repetition in the PWL text.</p>}
  </Dialog>;
}
