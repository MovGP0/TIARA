import { Rsx } from "../instruments/Rsx";
import { useRef, useState } from "react";
import { serialMonitor } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { Sequence } from "./types";

type SequenceCommand = { type: "LoadCommand" } | { type: "DraftEvent"; values: Sequence; cleared: boolean };

interface Props {
  session: string;
  initial: Sequence;
  onApply: (value: Sequence) => Promise<void>;
  onClose: () => void;
}

export function SequenceDialog({ session, initial, onApply, onClose }: Props)
{
  const values = useRef(initial);
  const [file, setFile] = useState<{ revision: number; loaded?: string }>({ revision: 0 });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function run(load: boolean)
  {
    setError(""); setBusy(true);
    try {
      if (load) {
        const contents = await serialMonitor.load(session);
        if (contents !== null) {
          values.current = { ...values.current, text: contents };
          setFile(previous => ({ loaded: contents, revision: previous.revision + 1 }));
        }
      } else {
        await onApply(values.current);
        onClose();
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <Dialog title="Timed sequence" className="serial-sequence" initialFocus="textarea" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => void run(false)} onCancel={onClose}>
    <Rsx key={session} view="SequenceDialog" snapshot={{ initial, ...file }} send={(event: SequenceCommand) => {
      if (event.type === "LoadCommand") { return run(true); }
      values.current = event.values;
      if (event.cleared) { setError(""); }
    }} />
  </Dialog>;
}
