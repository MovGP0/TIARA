import { useRef, useState } from "react";
import type { AxisFont } from "../analysis-results/axes";
import { chooseAxisFont } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";

type FontCommand = { Pick: AxisFont } | { Draft: AxisFont | null };
type FontResponse = { revision: number; font: AxisFont };

/** Manual font controls remain available when the system chooser cannot open. */
export function SignalFontDialog({ initial, reason, onClose }: {
  initial: AxisFont; reason: string; onClose: (font?: AxisFont) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const mounted = useRef(false);
  const [draft, setDraft] = useState<AxisFont | null>(null);
  const [picked, setPicked] = useState<FontResponse>();
  const [error, setError] = useState(reason);
  const [busy, setBusy] = useState(false);

  async function send(command: FontCommand) {
    if ("Draft" in command) {
      setDraft(command.Draft);
      if (mounted.current) { setError(""); }
      else { mounted.current = true; host.current?.querySelector("input")?.focus(); }
      return;
    }
    const button = host.current?.querySelector("button");
    if (!button) { return; }
    setBusy(true);
    try {
      const font = await chooseAxisFont(command.Pick, getComputedStyle(button).getPropertyValue("--text").trim());
      if (font) { setPicked(previous => ({ revision: (previous?.revision ?? 0) + 1, font })); }
    } catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  return <Dialog title="Set Font" className="signal-font-dialog" busy={busy} error={error}
    showHelp={false} helpAvailable={false} onCancel={() => onClose()} submitDisabled={!draft}
    onSubmit={() => { if (draft) { onClose(draft); } }}>
    <div ref={host} style={{ display: "contents" }}>
      <Rsx view="SignalFontDialog" snapshot={{ initial, picked }} send={send} />
    </div>
  </Dialog>;
}
