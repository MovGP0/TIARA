import { useId, useRef, useState } from "react";
import { native, openHelp, steadyStateDialog } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import type { SteadyStateAction, SteadyStateDraft, SteadyStateInfo } from "./types";

interface Props
{
  initial: SteadyStateInfo;
  onRun: (settings: SteadyStateDraft) => Promise<string | null>;
  onClose: () => void;
}

export function SteadyStateDialog({ initial, onRun, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  type SteadyEvent = Pick<SteadyStateInfo, "main" | "options">;
  const draft = useRef<SteadyEvent>(initial);
  const [revision, refresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(initial.error ?? "");
  const running = useRef(false);
  async function act(action: SteadyStateAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await steadyStateDialog(action);
      if (!reply.info) { onClose(); return; }
      setInfo(reply.info); draft.current = reply.info; refresh(n => n + 1); setError(reply.info.error ?? "");
      if (reply.request)
      {
        const why = await onRun(reply.request);
        if (why) { setError(why); return; }
        await steadyStateDialog({ type: "cancel", session: reply.info.session, main: reply.info.main });
        onClose();
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const child = info.options !== null;
  const mainAction = (type: "cancel" | "accept" | "openOptions") =>
    act({ type, session: info.session, main: draft.current.main });
  return <Dialog key={child ? "options" : "main"} title={child ? "Steady State Solver Options" : "Steady State Analysis"}
    busy={busy} error={error} helpAvailable={native} onHelp={() => void openHelp().catch(reason => setError(String(reason)))}
    onCancel={() => { void (child ? act({ type: "cancelOptions", session: info.session }) : mainAction("cancel")); }}
    onSubmit={() => {
      const { options } = draft.current;
      void (options ? act({ type: "acceptOptions", session: info.session, options }) : mainAction("accept"));
    }}
    actions={!child && <button type="button" disabled={busy} onClick={() => void mainAction("openOptions")}>Options…</button>}>
    <Rsx view="SteadyStateDialog" key={revision} snapshot={{ id, ...info }}
      send={(next: SteadyEvent) => { draft.current = next; setError(""); }} />
  </Dialog>;
}
