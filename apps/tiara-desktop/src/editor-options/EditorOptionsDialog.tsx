import { useRef, useState } from "react";
import type { AcBaseFunction } from "../analysis";
import { parameterDefaults, type BomHeadings } from "../bill-of-materials/types";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import "./editor-options.css";

export interface SchematicEditorOptions
{
  acBaseFunction: AcBaseFunction;
  renumberOnPaste: boolean;
  autosaveMinutes: number;
  autosaveHistory: number;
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
  const [minutes, setMinutes] = useState(String(initial.autosaveMinutes ?? 5));
  const [history, setHistory] = useState(String(initial.autosaveHistory ?? 5));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const saving = useRef(false);

  async function accept()
  {
    if (saving.current) { return; }
    if (!/^\d+$/.test(minutes) || Number(minutes) > 1440)
    {
      setError("Enter a whole number of minutes from 0 to 1440.");
      return;
    }
    if (!/^\d+$/.test(history) || Number(history) < 1 || Number(history) > 100)
    {
      setError("Keep between 1 and 100 autosave copies per document.");
      return;
    }
    saving.current = true;
    setBusy(true);
    setError("");
    try
    {
      await bridge.setSchematicEditorOptions({ ...options, autosaveMinutes: Number(minutes), autosaveHistory: Number(history) });
      onClose();
    }
    catch (reason) { setError(String(reason)); }
    finally { saving.current = false; setBusy(false); }
  }

  return <Dialog title="Editor Options" className="editor-options" busy={busy} error={error} initialFocus='input[type="radio"]:checked'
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
    <fieldset className="dialog-options autosave-settings">
      <legend>Autosave</legend>
      <div>
        <label className="dialog-field">Interval (minutes)
          <input type="number" min={0} max={1440} required value={minutes} aria-describedby="autosave-note"
            onChange={event => { setMinutes(event.target.value); setError(""); }} />
        </label>
        <label className="dialog-field">Copies per document
          <input type="number" min={1} max={100} required value={history}
            onChange={event => { setHistory(event.target.value); setError(""); }} />
        </label>
      </div>
      <small id="autosave-note">Set the interval to 0 to turn autosave off. Save each schematic or board under a name other than Noname first. Open copies from File → Recover autosave…</small>
    </fieldset>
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
