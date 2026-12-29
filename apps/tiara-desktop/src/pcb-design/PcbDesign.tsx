import { useEffect, useRef, useState } from "react";
import { onPcbExit, pcbDesign } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Board } from "./Board";
import { Wizard } from "./Wizard";
import type { PcbView, Request } from "./types";
import "./pcb-design.css";

export function PcbDesign({ initial, onClose }: { initial: PcbView; onClose: () => void })
{
  const [view, setView] = useState(initial);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const pending = useRef(false);

  async function send(request: Request, current = view)
  {
    if (pending.current) { return; }
    pending.current = true;
    setBusy(true);
    setError("");
    try
    {
      const result = await pcbDesign({ ...request, session: current.session, revision: current.revision });
      if (result) { setView(result); return result; }
      if (request.kind === "close") { onClose(); }
      else { setError("The PCB session closed unexpectedly."); }
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; setBusy(false); }
  }

  function close()
  {
    if (pending.current) { return; }
    if (view.proposal)
    {
      // Saving is unavailable until the preview has been resolved.
      void send({ kind: "discardRoutes" }).then(next =>
      {
        if (!next || next.proposal) { return; }
        if (next.dirty) { setConfirm(true); }
        else { void send({ kind: "close" }, next); }
      });
      return;
    }
    if (view.dirty) { setConfirm(true); }
    else { void send({ kind: "close" }); }
  }
  async function saveAndClose()
  {
    const saved = await send({ kind: "save" });
    if (saved && !saved.dirty) { await send({ kind: "close" }, saved); }
  }

  const latestClose = useRef(close);
  latestClose.current = close;
  useEffect(() =>
  {
    const unsubscribe = onPcbExit(() => latestClose.current()).catch(why => setError(String(why)));
    return () => { void unsubscribe.then(stop => stop?.()); };
  }, []);
  useEffect(() =>
  {
    if (!view.dirty) { return; }
    function warn(event: BeforeUnloadEvent) { event.preventDefault(); event.returnValue = ""; }
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [view.dirty]);

  const props = { view, busy, error: confirm ? "" : error, close, send };
  return <>
    {view.layout ? <Board {...props} layout={view.layout} /> : <Wizard {...props} />}
    {confirm && <Dialog title="Save PCB changes?" error={error} busy={busy} showHelp={false}
      helpAvailable={false} onSubmit={() => void saveAndClose()} submitLabel="Save" initialFocus="button.primary"
      onCancel={() => setConfirm(false)} onKeyDown={preventPrint}
      actions={<button type="button" disabled={busy} onClick={() => void send({ kind: "close" })}>Discard</button>}>
      Save changes to {view.name} before closing the board?
    </Dialog>}
  </>;
}

function preventPrint(event: React.KeyboardEvent)
{
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); }
}
