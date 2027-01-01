import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { DesignProps, Layout } from "./types";
import "./annotation.css";

type ReferenceCommand = { changes: Record<string, string>; problem: string; disabled: boolean };

export function BackAnnotation({ layout, name, busy, error, send, onClose }:
  Pick<DesignProps, "busy" | "error" | "send"> & { layout: Layout; name: string; onClose: () => void })
{
  const [pending, setPending] = useState<ReferenceCommand>();
  const [complete, setComplete] = useState("");
  const [submitted, setSubmitted] = useState(false);
  async function save()
  {
    if (!pending || pending.disabled) { return; }
    setSubmitted(true);
    const result = await send({ kind: "backAnnotate", changes: pending.changes });
    if (result?.message) { setComplete(result.message); }
  }
  return <Dialog title={complete ? "Reference changes exported" : "Back-annotate references"}
    className="pcb-sync" busy={busy} error={complete ? "" : pending?.problem || (submitted ? error : "")}
    onCancel={onClose} onSubmit={() => complete ? setComplete("") : void save()} showHelp={false} helpAvailable={false}
    submitLabel={complete ? "Review" : "Export pair…"} cancelLabel={complete ? "Done" : "Cancel"}
    submitDisabled={!complete && (!pending || pending.disabled)}>
    <Rsx<ReferenceCommand> view="BackAnnotation" snapshot={{ name, complete,
      parts: layout.parts.map(({ reference, value, footprint }) => ({ reference, value, footprint })) }}
      send={action => { setSubmitted(false); setPending(action); }} />
  </Dialog>;
}
