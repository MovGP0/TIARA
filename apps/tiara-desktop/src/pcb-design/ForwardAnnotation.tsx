import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { DesignProps, ForwardSummary } from "./types";
import "./annotation.css";

export function ForwardAnnotation({ summary: s, busy, error, send }: Pick<DesignProps, "busy" | "error" | "send"> & { summary: ForwardSummary })
{
  return <Dialog title="Update PCB from schematic" className="pcb-sync" busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel="Open updated copy" cancelLabel="Discard"
    initialFocus="footer button" onCancel={() => void send({ kind: "discardForward" })}
    onSubmit={() => void send({ kind: "applyForward" })}>
    <Rsx view="ForwardAnnotation" snapshot={s} />
  </Dialog>;
}
