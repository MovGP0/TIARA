import { useState } from "react";
import { FontFields } from "../analysis-results/AxisDialog";
import type { AxisFont } from "../analysis-results/axes";
import { chooseAxisFont } from "../bridge";
import { Dialog } from "../shared/Dialog";

/** Manual font controls remain available when the system chooser cannot open. */
export function SignalFontDialog({ initial, reason, onClose }: {
  initial: AxisFont; reason: string; onClose: (font?: AxisFont) => void;
})
{
  const [draft, setDraft] = useState(initial);
  const [error, setError] = useState(reason);
  const [busy, setBusy] = useState(false);
  const valid = draft.family.trim() && new TextEncoder().encode(draft.family).length <= 256
    && Number.isInteger(draft.sizePoints) && draft.sizePoints >= 1 && draft.sizePoints <= 144;
  return <Dialog title="Set Font" className="signal-font-dialog" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onCancel={() => onClose()} submitDisabled={!valid} onSubmit={() => onClose(draft)}>
    <FontFields label="Source" font={draft} onChange={(font) => { setDraft(font); setError(""); }}
      onPick={async (font, _, button) =>
      {
        setBusy(true);
        try
        {
          const selected = await chooseAxisFont(font, getComputedStyle(button).getPropertyValue("--text").trim());
          if (selected) { setDraft(selected); setError(""); }
        }
        catch (why) { setError(String(why)); }
        finally { setBusy(false); }
      }} />
  </Dialog>;
}
