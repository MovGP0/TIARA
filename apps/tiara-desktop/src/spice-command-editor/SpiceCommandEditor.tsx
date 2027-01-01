import { Rsx } from "../instruments/Rsx";
import { useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { SpiceCommandEditorAction, SpiceCommandInfo, SpiceCommandRow } from "./types";
import "./spice-command-editor.css";

interface Props
{
  initial: SpiceCommandInfo;
  onAction: (session: string, action: SpiceCommandEditorAction) => Promise<void>;
  onClose: () => void;
}

interface DraftEvent {
  type: "DraftEvent";
  permissions: { accept: boolean; place: boolean; label: string };
  rows: SpiceCommandRow[];
}
type EditorCommand = DraftEvent | { type: "RunCommand"; operation: "check" | "execute" };

export function SpiceCommandEditor({ initial, onAction, onClose }: Props)
{
  const rows = useRef(initial.rows);
  const [permissions, setPermissions] = useState<DraftEvent["permissions"]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [checked, setChecked] = useState(false);
  const pending = useRef(false);
  function dispatch(command: EditorCommand)
  {
    if (command.type === "RunCommand") { return send({ type: command.operation, rows: rows.current }); }
    rows.current = command.rows;
    setPermissions(command.permissions);
    setError("");
    setChecked(false);
  }

  async function send(action: SpiceCommandEditorAction)
  {
    if (pending.current) { return; }
    pending.current = true; setBusy(true); setError(""); setChecked(false);
    try {
      await onAction(initial.session, action);
      if (action.type === "check") { setChecked(true); }
      else { onClose(); }
    }
    catch (reason) { if (action.type === "cancel") { onClose(); } else { setError(String(reason)); } }
    finally { pending.current = false; setBusy(false); }
  }

  return <Dialog title="SPICE Command Editor" className="spice-command-editor" busy={busy} error={error}
    showHelp={false} helpAvailable={false} initialFocus="[data-spice-command]"
    onSubmit={() => void send({ type: "accept", rows: rows.current })} onCancel={() => void send({ type: "cancel" })}
    submitDisabled={!permissions?.accept}
    actions={permissions && <button type="button" disabled={busy || !permissions.place}
      onClick={() => void send({ type: "place", rows: rows.current })}>{permissions.label}</button>}>
    <Rsx key={initial.session} view="SpiceCommandEditor" snapshot={{ ...initial, busy, checked }} send={dispatch} />
  </Dialog>;
}
