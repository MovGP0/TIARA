import { useId, useRef, useState } from "react";
import { changeNumericalFormat, type NumericalControls, type NumericalInfo } from "../bridge";
import { Dialog } from "../shared/Dialog";
import "./numerical-format.css";

interface Props
{
  initial: NumericalInfo;
  owner?: string;
  onChanged: () => void;
  onClose: () => void;
}

const defaults = {
  notation: 0, angle: 1, complex: 0, imaginary: 1,
  precision: "4", differentiationStep: "0.01", integrationSubdivisions: "100",
};

const choices = [
  ["notation", "Notation", ["SCL · Scaled", "FIX · Fixed", "EXP · Exponential"]],
  ["angle", "Angle unit", ["DEG · Degrees", "RAD · Radians"]],
  ["complex", "Complex format", ["Algebraic", "Polar"]],
  ["imaginary", "Imaginary unit", ["i", "j"]],
] as const;

export function NumericalFormatDialog({ initial, owner, onChanged, onClose }: Props)
{
  const [controls, setControls] = useState(initial.controls);
  const [partial, setPartial] = useState(false);
  const [permission, setPermission] = useState(initial.controls.allowComponentValues);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const help = useId();

  function edit(update: Partial<NumericalControls>)
  {
    setControls({ ...controls, ...update });
    setError("");
  }

  async function finish(values: NumericalControls | null)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      // The desktop can accept display settings before it validates the calculus inputs.
      const reply = await changeNumericalFormat(initial.session, values, owner);
      if (reply.changed) { onChanged(); }
      if (!reply.error) { onClose(); return; }
      if (reply.permissionChanged && values) { setPermission(values.allowComponentValues); }
      if (reply.changed || reply.permissionChanged) { setPartial(true); }
      setError(reply.error);
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }

  return <Dialog title="Numerical format & Precisions" className="numerical-format" busy={busy} error={error}
    showHelp={false} helpAvailable={false} initialFocus="select" onSubmit={() => void finish(controls)}
    onCancel={() => void finish(null)} actions={<button type="button" disabled={busy}
      onClick={() => edit({ ...defaults, allowComponentValues: permission })}>Defaults</button>}>
    <fieldset>
      <legend>Display</legend>
      <div className="numerical-grid">
        {choices.map(([key, label, options]) =>
          <label key={key}>{label}<select value={controls[key]} onChange={event => edit({ [key]: Number(event.target.value) })}>
            {options.map((name, value) => <option key={value} value={value}>{name}</option>)}
          </select></label>)}
        <label>Display precision<input value={controls.precision} inputMode="numeric" aria-describedby={help + "-precision"}
          onChange={event => edit({ precision: event.target.value })} /></label>
        <small id={help + "-precision"}>Use 0 to 12 digits. Component values keep their full precision.</small>
      </div>
    </fieldset>
    <fieldset>
      <legend>Calculation</legend>
      <div className="numerical-grid">
        <label>Differentiation step<input value={controls.differentiationStep} spellCheck={false}
          onChange={event => edit({ differentiationStep: event.target.value })} /></label>
        <label>Integration subdivisions<input value={controls.integrationSubdivisions} inputMode="numeric"
          onChange={event => edit({ integrationSubdivisions: event.target.value })} /></label>
      </div>
    </fieldset>
    <small>{owner === undefined ? "Save the Interpreter program to keep these settings in its .ipr file."
      : "TIARA remembers these settings in Design Tool preferences."}</small>
    <div className="numerical-permission">
      <label className="dialog-check"><input type="checkbox" checked={controls.allowComponentValues}
        aria-describedby={help + "-permission"} onChange={event => edit({ allowComponentValues: event.target.checked })} />
        Enable modifying component values</label>
      <small id={help + "-permission"}>Interpreter runs can propose changes for review. Design Tool runs always apply explicitly.
        Both tools share this permission for the current session. It is never saved to a file.</small>
    </div>
    {partial && <small role="status">Some changes have already been applied. Cancel will keep those changes.</small>}
  </Dialog>;
}
