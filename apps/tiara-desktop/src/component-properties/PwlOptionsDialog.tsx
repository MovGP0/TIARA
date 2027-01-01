import { useRef, useState } from "react";
import { pwlSignalOptions, type PwlOptions } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";

interface Props {
  initial: PwlOptions;
  repeat: string;
  onAccept: (text: string, repeat: string) => void;
  onCancel: () => void;
}

type OptionsCommand = { scales: [string, string]; repeat: string };

export function PwlOptionsDialog({ initial, repeat, onAccept, onCancel }: Props) {
  const draft = useRef<OptionsCommand>({ scales: initial.scales, repeat });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function apply() {
    setBusy(true);
    setError("");
    const options = draft.current;
    try {
      const result = await pwlSignalOptions(initial.text, options.scales);
      onAccept(result.text, options.repeat);
    } catch (why) { setError(String(why)); setBusy(false); }
  }

  return <Dialog title="PWL Options" className="pwl-options" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => { void apply(); }} onCancel={onCancel}>
    <Rsx view="PwlOptionsDialog" snapshot={{ scales: initial.scales, explicitRepeat: initial.explicitRepeat, repeat }}
      send={(options: OptionsCommand) => { draft.current = options; }} />
  </Dialog>;
}
