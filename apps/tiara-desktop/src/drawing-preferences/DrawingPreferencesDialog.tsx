import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { DrawingPreferencesAction, DrawingPreferencesInfo } from "./types";

interface Props
{
  initial: DrawingPreferencesInfo;
  interpreter?: boolean;
  changePreferences?: typeof bridge.changeDrawingPreferences;
  onClose: (accepted: boolean) => void;
}

export function DrawingPreferencesDialog({ initial, interpreter, changePreferences = bridge.changeDrawingPreferences, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [revision, refresh] = useState(0);
  const [sequence, submit] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  async function change(action: DrawingPreferencesAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await changePreferences(initial.session, action);
      if (reply.info) { setInfo(reply.info); refresh(n => n + 1); setError(reply.error ?? ""); }
      else { onClose(action.type === "accept"); }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Drawing Preferences" busy={busy} error={error}
    onSubmit={() => submit(n => n + 1)} onCancel={() => { void change({ type: "cancel" }); }}
    helpAvailable={bridge.native} onHelp={() => void bridge.openHelp().catch(reason => setError(String(reason)))}
    actions={<button type="button" disabled={busy} onClick={() => { void change({ type: "defaults" }); }}>Set Default</button>}>
    <Rsx view="DrawingPreferencesDialog" snapshot={{ info, revision, sequence, interpreter: !!interpreter }}
      send={(action: DrawingPreferencesAction | { type: "clear" }) => {
        if (action.type === "clear") setError("");
        else void change(action);
      }} />
  </Dialog>;
}
