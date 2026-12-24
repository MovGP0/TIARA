import { useState } from "react";
import type { TransientSettings } from "../analysis";
import { Dialog } from "../shared/Dialog";

interface Props
{
  settings: TransientSettings; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: TransientSettings) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function TransientDialog({ settings, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(settings));
  const [error, setError] = useState("");
  function change(update: Partial<TransientSettings>) { setError(""); setDraft({ ...draft, ...update }); }
  return <Dialog title="Transient Analysis" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp} helpAvailable={helpAvailable}
    onSubmit={() => { void onSubmit(draft).then((why) => { if (why) { setError(why); } }); }}>
    <TransientFields draft={draft} change={change} />
  </Dialog>;
}

export function TransientFields({ draft, change }: { draft: TransientSettings; change: (update: Partial<TransientSettings>) => void })
{
  const integration = draft.integration;
  return <>
    <label className="dialog-field">Start display [s]<input value={draft.startDisplay} maxLength={256} onChange={(event) => change({ startDisplay: event.target.value })} /></label>
    <label className="dialog-field">End display [s]<input value={draft.endDisplay} maxLength={256} onChange={(event) => change({ endDisplay: event.target.value })} /></label>
    <label className="dialog-field">Maximum time step [s]<input value={draft.maxStep ?? ""} maxLength={256} placeholder="Automatic"
      title="Leave blank to use the circuit setting. A smaller step refines the calculation between displayed samples."
      onChange={(event) => change({ maxStep: event.target.value || undefined })} /></label>
    <fieldset className="dialog-options"><legend>Starting point</legend>
      {([['calculateOperatingPoint', 'Calculate operating point'], ['useInitialConditions', 'Use initial conditions'], ['zeroInitialValues', 'Zero initial values']] as const).map(([value, name]) => <label key={value}><input type="radio" name="starting-point" checked={draft.startingPoint === value} onChange={() => change({ startingPoint: value })} />{name}</label>)}
    </fieldset>
    <label className="dialog-check"><input type="checkbox" checked={draft.drawExcitation} onChange={(event) => change({ drawExcitation: event.target.checked })} />Draw excitation</label>
    <label className="dialog-check"><input type="checkbox" checked={draft.useSwitchModel} onChange={(event) => change({ useSwitchModel: event.target.checked })} />Use switch model</label>
    <label className="dialog-field">Integration method<select value={integration?.method ?? "default"} onChange={(event) =>
      change({ integration: event.target.value === "default" ? undefined : { method: event.target.value === "gear" ? "gear" : "trapezoidal", order: 2 } })}>
      <option value="default">Default</option><option value="trapezoidal">Trapezoidal</option><option value="gear">Gear</option>
    </select></label>
    {integration &&
      <label className="dialog-field">Integration order<select value={integration.order} onChange={(event) =>
        change({ integration: { ...integration, order: Number(event.target.value) } })}>
        {Array.from({ length: integration.method === "gear" ? 6 : 2 }, (_, index) => index + 1).map((order) =>
          <option key={order} value={order}>{order}</option>)}
      </select></label>
    }
  </>;
}
