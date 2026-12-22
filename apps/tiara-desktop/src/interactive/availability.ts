import type { InteractiveMode, InteractiveView } from "./types";

export function interactiveModeState(view: InteractiveView, owner: string | undefined, available: boolean, mode: InteractiveMode)
{
  const owned = !!view.status && view.status.owner === owner;
  return {
    disabled: !available || !owned || (view.operation !== null && view.operation !== "start" && view.operation !== "tick"),
    checked: owned && view.status?.mode === mode,
  };
}

export function canStartInteractive(view: InteractiveView, owner: string | undefined, eligible: boolean): boolean
{
  return eligible && !!view.status && view.status.owner === owner && !view.status.running && !view.status.busy && view.operation === null;
}

export function canStopInteractive(view: InteractiveView, owner: string | undefined, available: boolean): boolean
{
  return available && !!view.status && view.status.owner === owner && view.operation !== "stop" &&
    (view.status.running || view.status.busy || view.operation === "start");
}
