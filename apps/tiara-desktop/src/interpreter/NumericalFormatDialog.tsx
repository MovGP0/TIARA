import { Rsx } from "../instruments/Rsx";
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

export function NumericalFormatDialog({ initial, owner, onChanged, onClose }: Props)
{
  const controls = useRef(initial.controls);
  const [reset, defaults] = useState(0);
  const [partial, setPartial] = useState(false);
  const [permission, setPermission] = useState(initial.controls.allowComponentValues);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const help = useId();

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
    showHelp={false} helpAvailable={false} initialFocus="select" onSubmit={() => void finish(controls.current)}
    onCancel={() => void finish(null)} actions={<button type="button" disabled={busy}
      onClick={() => defaults(value => value + 1)}>Defaults</button>}>
    <Rsx key={initial.session} view="NumericalFormatDialog" snapshot={{
      initial: initial.controls, help, design: owner !== undefined, permission, partial, reset,
    }} send={(event: { type: "DraftEvent"; values: NumericalControls }) => {
      controls.current = event.values;
      setError("");
    }} />
  </Dialog>;
}
