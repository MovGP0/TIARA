import { useId, useRef, useState } from "react";
import { ltspiceImport } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { LtspiceImportAction, LtspiceImportInfo, LtspiceImportReply } from "./types";

interface Props
{
  initial: LtspiceImportInfo;
  onAction: (action: LtspiceImportAction) => Promise<LtspiceImportReply>;
  onClose: () => void;
}

export function LtspiceImportDialog({ initial, onAction, onClose }: Props)
{
  const id = useId();
  const [fileName, setFileName] = useState(initial.fileName);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const running = useRef(false);
  async function act(action: LtspiceImportAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setMessage("");
    try
    {
      const reply = action.type === "import" ? await onAction(action) : await ltspiceImport(action);
      if (!reply.info) { onClose(); return; }
      setFileName(reply.info.fileName);
    }
    catch (reason) { setMessage(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="LTspice Import" busy={busy} error="" showHelp={false} helpAvailable={false}
    initialFocus={`[id="${id}-file"]`}
    onSubmit={() => { void act({ type: "import", session: initial.session, fileName }); }}
    onCancel={() => { void act({ type: "cancel", session: initial.session }); }}>
    <label className="dialog-field" htmlFor={`${id}-file`}>File name
      <input id={`${id}-file`} value={fileName} onChange={(event) => { setFileName(event.target.value); setMessage(""); }} />
    </label>
    <button type="button" disabled={busy} onClick={() => { void act({ type: "browse", session: initial.session, fileName }); }}>Select file</button>
    <fieldset className="dialog-options"><legend>Messages</legend><p role="status" aria-live="polite">{message || (busy ? "Working…" : "\u00a0")}</p></fieldset>
    <p className="dialog-hint">Symbol and pin conversion is incomplete. Named nets and SPICE directives are not imported yet.</p>
  </Dialog>;
}
