import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { PlotBinding } from "./plotBindings";

type Slot = { index?: number; label: string };

// A grid can reference the same axes as a different grid. Keep the saved
// order and duplicates, and keep an absent reference distinct from slot 1.
export function gridReference(bindings: PlotBinding[]): Slot[] | null
{
  if (bindings.length < 2 || bindings.some(({ plot }) => plot.xAxis == null || plot.yAxis == null)) { return null; }
  const grids = bindings.find(({ plot }) => plot.gridAxes?.length)?.plot.gridAxes;
  if (!grids) { return [{ label: "All displayed axes (no saved pair)" }]; }
  return grids.map(([x, y]) =>
  {
    const target = bindings.find(({ plot }) => plot.xAxis === x && plot.yAxis === y);
    const horizontal = bindings.find(({ plot }) => plot.xAxis === x)?.state.axes.x.title || "X " + x;
    const vertical = bindings.find(({ plot }) => plot.yAxis === y)?.state.axes.y.title || "Y " + y;
    return { index: target?.index, label: horizontal + " / " + vertical };
  });
}

export function GridDialog({ bindings, slots, visible, helpAvailable, onHelp, onCancel, onSubmit }: {
  bindings: PlotBinding[]; slots: Slot[]; visible: boolean; helpAvailable: boolean;
  onHelp: () => void; onCancel: () => void; onSubmit: (slot: number, target: number | undefined, visible: boolean) => Promise<void>;
})
{
  const [slot, setSlot] = useState(0);
  const [target, setTarget] = useState(slots[0].index);
  const [show, setShow] = useState(visible);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function apply()
  {
    setBusy(true); setError("");
    try { await onSubmit(slot, target, show); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title="Grid reference axes" busy={busy} error={error} helpAvailable={helpAvailable}
    onHelp={onHelp} onCancel={onCancel} onSubmit={apply}>
    <label className="dialog-check"><input type="checkbox" checked={show} onChange={event => setShow(event.target.checked)} />
      Display grid on this page</label>
    {slots.length > 1 && <label className="dialog-field">Grid slot<select value={slot} aria-label="Grid slot" onChange={event =>
    {
      const index = Number(event.target.value);
      setSlot(index); setTarget(slots[index].index); setError("");
    }}>
      {slots.map(({ label }, index) => <option value={index} key={index}>{index + 1} · {label}</option>)}
    </select></label>}
    <fieldset className="dialog-options"><legend>Reference axes for this diagram</legend>
      {slots[slot].index == null && <label><input type="radio" name="grid-reference" checked={target == null}
        onChange={() => setTarget(undefined)} />{slots[slot].label}</label>}
      {bindings.map(({ state, plot, index }) => <label key={index}>
        <input type="radio" name="grid-reference" checked={target === index} onChange={() => { setTarget(index); setError(""); }} />
        <span><strong>{state.axes.x.title || "X " + plot.xAxis} / {state.axes.y.title || "Y " + plot.yAxis}</strong>
          <br />{plot.curves.map((curve, i) => state.styles[i]?.title ?? curve.name).join(", ")}</span></label>)}
    </fieldset>
    <p className="presentation-hint">Grid lines follow the selected tick marks. Each channel keeps its own axes and recorded samples.</p>
  </Dialog>;
}
