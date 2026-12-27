import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { DrawingControls, DrawingPreferencesAction, DrawingPreferencesInfo, DrawingType } from "./types";

interface Props
{
  initial: DrawingPreferencesInfo;
  changePreferences?: typeof bridge.changeDrawingPreferences;
  onClose: (accepted: boolean) => void;
}

const fields = [
  ["parameterUnit", "Unit of parameter"], ["resultUnit", "Unit of result"],
  ["parameterName", "Name of parameter"], ["resultName", "Name of result"],
  ["leftLimit", "Left limit"], ["rightLimit", "Right limit"], ["subdivisions", "Interval subdivision"],
] as const;

export function DrawingPreferencesDialog({ initial, changePreferences = bridge.changeDrawingPreferences, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [controls, setControls] = useState<DrawingControls>(initial.controls);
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
      if (reply.info) { setInfo(reply.info); setControls(reply.info.controls); setError(reply.error ?? ""); }
      else { onClose(action.type === "accept"); }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Drawing Preferences" busy={busy} error={error}
    onSubmit={() => { void change({ type: "accept", controls }); }} onCancel={() => { void change({ type: "cancel" }); }}
    helpAvailable={bridge.native} onHelp={() => void bridge.openHelp().catch(reason => setError(String(reason)))}
    actions={<button type="button" disabled={busy} onClick={() => { void change({ type: "defaults" }); }}>Set Default</button>}>
    {fields.map(([key, label]) => <label key={key} className="dialog-field">{label}<input value={controls[key]} maxLength={4096}
      disabled={!info.limitsEnabled && (key === "leftLimit" || key === "rightLimit")}
      onChange={(event) => { setControls((current) => ({ ...current, [key]: event.target.value })); setError(""); }} /></label>)}
    <label className="dialog-field">Type<select value={controls.drawingType} onChange={(event) => { void change({ type: "mode", value: event.target.value as DrawingType }); }}>
      {info.choices.map((choice) => <option key={choice.value} value={choice.value}>{choice.label}</option>)}
    </select></label>
    <small role="status" style={{ color: "var(--muted)" }}>Drawing settings</small>
  </Dialog>;
}
