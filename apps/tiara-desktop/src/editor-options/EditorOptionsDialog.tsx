import { useRef, useState } from "react";
import type { AcBaseFunction } from "../analysis";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";

export interface SchematicEditorOptions
{
  acBaseFunction: AcBaseFunction;
  renumberOnPaste: boolean;
}

interface Props
{
  initial: SchematicEditorOptions;
  helpAvailable: boolean;
  onClose: () => void;
}

export function EditorOptionsDialog({ initial, helpAvailable, onClose }: Props)
{
  const [options, setOptions] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const saving = useRef(false);

  async function accept()
  {
    if (saving.current) { return; }
    saving.current = true;
    setBusy(true);
    setError("");
    try { await bridge.setSchematicEditorOptions(options); onClose(); }
    catch (reason) { setError(String(reason)); }
    finally { saving.current = false; setBusy(false); }
  }

  return <Dialog title="Editor Options" busy={busy} error={error} initialFocus='input[type="radio"]:checked'
    onSubmit={() => { void accept(); }} onCancel={onClose} helpAvailable={helpAvailable}
    onHelp={() => { void bridge.helpEditorOptions().catch((reason) => setError(String(reason))); }}>
    <fieldset className="dialog-options" disabled={busy}>
      <legend>Base function for AC</legend>
      {([["sine", "Sine"], ["cosine", "Cosine"]] as const).map(([value, name]) =>
        <label key={value}><input type="radio" name="ac-base-function" value={value}
          checked={options.acBaseFunction === value} onChange={() => { setOptions({ ...options, acBaseFunction: value }); setError(""); }} />{name}</label>)}
    </fieldset>
    <p>Applies to new AC nodal analyses.</p>
    <label><input type="checkbox" checked={options.renumberOnPaste} disabled={busy}
      onChange={(event) => { setOptions({ ...options, renumberOnPaste: event.currentTarget.checked }); setError(""); }} />Renumber Components on Paste</label>
  </Dialog>;
}
