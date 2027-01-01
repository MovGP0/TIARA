import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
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

type GridCommand =
  | { type: "clear" }
  | { type: "apply"; slot: number; target?: number; visible: boolean };

export function GridDialog({ bindings, slots, visible, helpAvailable, onHelp, onCancel, onSubmit }: {
  bindings: PlotBinding[]; slots: Slot[]; visible: boolean; helpAvailable: boolean;
  onHelp: () => void; onCancel: () => void; onSubmit: (slot: number, target: number | undefined, visible: boolean) => Promise<void>;
})
{
  const [submit, setSubmit] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function dispatch(command: GridCommand)
  {
    setError("");
    if (command.type === "clear") { return; }
    setBusy(true);
    try { await onSubmit(command.slot, command.target, command.visible); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title="Grid reference axes" busy={busy} error={error} helpAvailable={helpAvailable}
    onHelp={onHelp} onCancel={onCancel} onSubmit={() => setSubmit(value => value + 1)}>
    <Rsx view="GridDialog" send={dispatch} snapshot={{
      slots, visible, submit,
      bindings: bindings.map(({ state, plot, index }) => ({
        index, x: plot.xAxis, y: plot.yAxis, horizontal: state.axes.x.title, vertical: state.axes.y.title,
        curves: plot.curves.map((curve, i) => state.styles[i]?.title ?? curve.name),
      })),
    }} />
  </Dialog>;
}
