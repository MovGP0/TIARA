import { useId, useRef, useState } from "react";
import { native, openHelp, steadyStateDialog } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { chooseIntegration, integrationOrders } from "./domain";
import type { OptionsDraft, SteadyStateAction, SteadyStateDraft, SteadyStateInfo } from "./types";

interface Props
{
  initial: SteadyStateInfo;
  onRun: (settings: SteadyStateDraft) => Promise<string | null>;
  onClose: () => void;
}

export function SteadyStateDialog({ initial, onRun, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  const [main, setMain] = useState(() => structuredClone(initial.main));
  const [options, setOptions] = useState<OptionsDraft | null>(() => structuredClone(initial.options));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(initial.error ?? "");
  const running = useRef(false);
  function change(update: Partial<SteadyStateDraft>)
  {
    setError(""); setMain((current) => ({ ...current, ...update }));
  }
  function mainValue(row: number, value: string)
  {
    setError(""); setMain((current) =>
    {
      const values = [...current.values] as SteadyStateDraft["values"]; values[row] = value;
      return { ...current, values };
    });
  }
  function optionValue(row: number, value: string)
  {
    setError(""); setOptions((current) =>
    {
      if (!current) { return current; }
      const values = [...current.values] as OptionsDraft["values"]; values[row] = value;
      return { values };
    });
  }
  async function act(action: SteadyStateAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await steadyStateDialog(action);
      if (!reply.info) { onClose(); return; }
      setInfo(reply.info); setMain(reply.info.main); setOptions(reply.info.options); setError(reply.info.error ?? "");
      if (reply.request)
      {
        const why = await onRun(reply.request);
        if (why) { setError(why); return; }
        await steadyStateDialog({ type: "cancel", session: reply.info.session, main: reply.info.main });
        onClose();
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const child = options !== null;
  const orders = integrationOrders(main.integrationMethod);
  return <Dialog key={child ? "options" : "main"} title={child ? "Steady State Solver Options" : "Steady State Analysis"}
    busy={busy} error={error} helpAvailable={native} onHelp={() => void openHelp().catch(reason => setError(String(reason)))}
    onCancel={() => { void act(child ? { type: "cancelOptions", session: info.session } : { type: "cancel", session: info.session, main }); }}
    onSubmit={() => { void act(options ? { type: "acceptOptions", session: info.session, options } : { type: "accept", session: info.session, main }); }}
    actions={!child && <button type="button" disabled={busy} onClick={() => { void act({ type: "openOptions", session: info.session, main }); }}>Options…</button>}>
    {options ? info.optionFields.map((field, row) => <label className="dialog-field" key={field.caption}>{field.caption}{field.unit ? ` [${field.unit}]` : ""}
      <input value={options.values[row]} onChange={(event) => optionValue(row, event.target.value)} /></label>)
      : <>
        {info.mainFields.map((field, row) => <label className="dialog-field" key={field.caption}>{field.caption} [{field.unit}]
          <input value={main.values[row]} onChange={(event) => mainValue(row, event.target.value)} /></label>)}
        <fieldset className="dialog-options"><legend>Transient control</legend>
          {([["calculateOperatingPoint", "Calculate operating point"], ["useInitialConditions", "Use initial conditions"], ["zeroInitialValues", "Zero initial values"]] as const).map(([value, label]) => <label key={value}>
            <input type="radio" name={`${id}-control`} checked={main.transientControl === value} onChange={() => change({ transientControl: value })} />{label}</label>)}
          <label><input type="checkbox" checked={main.drawExcitation} onChange={(event) => change({ drawExcitation: event.target.checked })} />Draw excitation</label>
        </fieldset>
        <fieldset className="dialog-options"><legend>Integration method</legend>
          {([["trapezoidal", "Trapezoidal"], ["gear", "Gear"]] as const).map(([value, label]) => <label key={value}>
            <input type="radio" name={`${id}-integration`} checked={main.integrationMethod === value} onChange={() => { setError(""); setMain((current) => chooseIntegration(current, value)); }} />{label}</label>)}
          <label className="dialog-field">Integration order<select value={main.integrationOrder} onChange={(event) => change({ integrationOrder: Number(event.target.value) })}>
            {orders.map((order) => <option key={order} value={order}>{order}</option>)}
          </select></label>
        </fieldset>
        <fieldset className="dialog-options"><legend>Method</legend>
          {([["transient", "Transient"], ["finiteDifferenceJacobian", "Finite-difference Jacobian"], ["broydenUpdateJacobian", "Broyden update Jacobian"]] as const).map(([value, label]) => <label key={value}>
            <input type="radio" name={`${id}-method`} checked={main.method === value} onChange={() => change({ method: value })} />{label}</label>)}
        </fieldset>
        <p className="dialog-hint">Steady-state simulation is not yet available. You can edit and validate the settings; existing results stay unchanged.</p>
      </>}
  </Dialog>;
}
