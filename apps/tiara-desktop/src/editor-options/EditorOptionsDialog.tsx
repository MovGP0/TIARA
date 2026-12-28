import { useRef, useState } from "react";
import type { AcBaseFunction } from "../analysis";
import { parameterDefaults, type BomHeadings } from "../bill-of-materials/types";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";

export interface SchematicEditorOptions
{
  acBaseFunction: AcBaseFunction;
  renumberOnPaste: boolean;
  /** Stores future raster imports and bitmap pastes as GIF (`SavePictureAsGIF`). */
  savePictureAsGif: boolean;
  bomHeadings?: BomHeadings;
}

interface Props
{
  initial: SchematicEditorOptions;
  helpAvailable: boolean;
  onClose: () => void;
}

export function EditorOptionsDialog({ initial, helpAvailable, onClose }: Props)
{
  // A reply without the field (an older backend) keeps the checkbox controlled and off.
  const [options, setOptions] = useState<SchematicEditorOptions>(() => ({ ...initial, savePictureAsGif: initial.savePictureAsGif === true }));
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
    <label><input type="checkbox" checked={options.savePictureAsGif} disabled={busy} aria-describedby="save-picture-as-gif-note"
      onChange={(event) => { setOptions({ ...options, savePictureAsGif: event.currentTarget.checked }); setError(""); }} />Save new bitmap pictures as GIF</label>
    <p id="save-picture-as-gif-note">Applies to raster pictures imported or bitmaps pasted from now on. Pictures already on the sheet are unchanged. GIF uses a limited palette of 256 colours, so photographs and gradients can lose detail.</p>
    <fieldset className="dialog-options">
      <legend>Component Parameter Names</legend>
      <div>
        {parameterDefaults.map((fallback, index) => <label className="dialog-field" key={index}>
          Parameter #{index + 1}
          <input value={options.bomHeadings?.[index] ?? ""} placeholder={fallback} onChange={event =>
          {
            const bomHeadings: BomHeadings = options.bomHeadings ? [...options.bomHeadings] : ["", "", "", ""];
            bomHeadings[index] = event.target.value;
            setOptions({ ...options, bomHeadings });
            setError("");
          }} />
        </label>)}
      </div>
      <small>These names appear in Properties and the Bill of Materials for all designs. Leave a field blank to use its default name.</small>
    </fieldset>
  </Dialog>;
}
