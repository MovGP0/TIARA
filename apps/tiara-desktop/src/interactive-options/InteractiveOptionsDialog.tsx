import { useId, useRef, useState } from "react";
import { helpInteractiveOptions } from "../bridge";
import { Rsx } from "../instruments/Rsx";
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
  const fields = useRef(initial.fields);
  const [revision, refresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(initial.error ?? "");
  const running = useRef(false);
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
      setInfo(reply.info); fields.current = reply.info.fields; refresh(n => n + 1); setError(reply.info.error ?? "");
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Interactive Mode - Options" busy={busy} error={error}
    helpAvailable={info.helpAvailable} onHelp={() => { void act("help"); }}
    initialFocus="[data-interactive-time='simulation']"
    onSubmit={() => { void act({ type: "accept", session: info.session, fields: fields.current }); }}
    onCancel={() => { void act({ type: "cancel", session: info.session }); }}>
    <Rsx view="InteractiveOptionsDialog" key={revision} snapshot={{ id, fields: info.fields, transientModes: info.transientModes }}
      send={(next: InteractiveOptionsFields) => { fields.current = next; setError(""); }} />
  </Dialog>;
}
