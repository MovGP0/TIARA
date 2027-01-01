import { useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";

type View = "AcNodalDialog" | "AcTimeDialog" | "FrequencyDialog" | "AcTransferDialog" | "DcTransferDialog"
  | "NoiseAnalysisDialog" | "TransientDialog" | "FourierSeriesDialog";

interface Props<T>
{
  view: View; title: string; className?: string; snapshot: object; busy: boolean; helpAvailable?: boolean;
  onSubmit: (draft: T) => Promise<string | null | void>; onCancel: () => void; onHelp?: () => void | Promise<void>;
  onDraw?: (id: string) => Promise<void>;
}

// Keep native calls and the modal focus trap in the browser. The view owns
// the draft, validation and the point at which a returned error is dismissed.
export function SimulationDialog<T>({ view, title, className, snapshot, busy, helpAvailable, onSubmit, onCancel, onHelp, onDraw }: Props<T>)
{
  const ref = useModal();
  const [failure, setFailure] = useState({ attempt: 0, message: "" });
  const running = useRef(false);
  async function send(command: "Cancel" | "Help" | { Apply: T } | { Draw: string })
  {
    if (busy || running.current) { return; }
    if (command === "Cancel") { onCancel(); return; }
    running.current = true;
    try {
      if (command === "Help") { await onHelp?.(); }
      else if ("Draw" in command) { await onDraw?.(command.Draw); }
      else {
        const message = await onSubmit(command.Apply);
        if (message) { setFailure(previous => ({ attempt: previous.attempt + 1, message })); }
      }
    } catch (reason) {
      setFailure(previous => ({ attempt: previous.attempt + 1, message: String(reason) }));
    } finally { running.current = false; }
  }
  // Escape can arrive while the WASM form is still mounting. Dispatch it
  // directly instead of waiting for a rendered Cancel button.
  return <dialog ref={ref} className={`workbench-dialog ${className ?? ""}`} aria-label={title} aria-busy={busy}
    aria-modal="true" tabIndex={-1} onCancel={event => { event.preventDefault(); void send("Cancel"); }}
    onKeyDown={event => {
      event.stopPropagation();
      if (event.key === "Escape") {
        event.preventDefault();
        if (!event.repeat) { void send("Cancel"); }
        return;
      }
      trapFocus(event, event.currentTarget);
      if (helpAvailable !== undefined) { handleHelpKey(event, helpAvailable ? () => void send("Help") : undefined); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>
    <Rsx view={view} snapshot={{ ...snapshot, title, busy, helpAvailable, failure }} send={send} />
  </dialog>;
}

export function AcNodalDialog({ title = "AC Nodal Voltages", frequency, ...props }: {
  title?: string; frequency: string; busy: boolean; helpAvailable: boolean;
  onSubmit: (frequency: string) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
})
{
  return <SimulationDialog view="AcNodalDialog" title={title} snapshot={{ frequency }} {...props} />;
}
