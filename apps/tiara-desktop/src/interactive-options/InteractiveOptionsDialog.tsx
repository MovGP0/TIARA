import { useId, useRef, useState } from "react";
import { helpInteractiveOptions } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { InteractiveOptionsAction, InteractiveOptionsFields, InteractiveOptionsInfo, InteractiveOptionsReply } from "./types";

interface Props
{
  initial: InteractiveOptionsInfo;
  onAction: (action: InteractiveOptionsAction) => Promise<InteractiveOptionsReply>;
  onClose: () => void;
}

export function InteractiveOptionsDialog({ initial, onAction, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  const [fields, setFields] = useState(() => ({ ...initial.fields }));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(initial.error ?? "");
  const running = useRef(false);
  function change(update: Partial<InteractiveOptionsFields>)
  {
    setError("");
    setFields((current) => ({ ...current, ...update }));
  }
  async function act(action: InteractiveOptionsAction | "help")
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      if (action === "help")
      {
        await helpInteractiveOptions(info.session);
        return;
      }
      const reply = await onAction(action);
      if (!reply.info) { onClose(); return; }
      setInfo(reply.info); setFields(reply.info.fields); setError(reply.info.error ?? "");
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Interactive Mode - Options" busy={busy} error={error}
    helpAvailable={info.helpAvailable} onHelp={() => { void act("help"); }}
    initialFocus="[data-interactive-time='simulation']"
    onSubmit={() => { void act({ type: "accept", session: info.session, fields }); }}
    onCancel={() => { void act({ type: "cancel", session: info.session }); }}>
    <label className="dialog-field">Simulation time unit (s)
      <input data-interactive-time="simulation" value={fields.simulationTimeUnitText} onChange={(event) => change({ simulationTimeUnitText: event.target.value })} />
    </label>
    <label className="dialog-field">Animation time unit (s)
      <input value={fields.animationTimeUnitText} onChange={(event) => change({ animationTimeUnitText: event.target.value })} />
    </label>
    <label className="dialog-field">End time (Single-shot) (s)
      <input value={fields.singleShotEndTimeText} onChange={(event) => change({ singleShotEndTimeText: event.target.value })} />
    </label>
    <label><input type="checkbox" checked={fields.soundEnabled} onChange={(event) => change({ soundEnabled: event.target.checked })} />Sound effects enabled</label>
    <fieldset className="dialog-options"><legend>Transient initial values</legend>
      {info.transientModes.map((label, index) => <label key={label}>
        <input type="radio" name={`${id}-initial-values`} checked={fields.transientModeIndex === index} onChange={() => change({ transientModeIndex: index })} />{label}
      </label>)}
    </fieldset>
  </Dialog>;
}
