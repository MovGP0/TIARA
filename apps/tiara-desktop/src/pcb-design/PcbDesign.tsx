import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { onPcbExit, pcbDesign } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Board } from "./Board";
import { Wizard } from "./Wizard";
import type { PcbView, Request } from "./types";
import "./pcb-design.css";

interface Props
{
  initial: PcbView;
  active: boolean;
  visible: boolean;
  closeRequest: number;
  detached?: boolean;
  execute?: typeof pcbDesign;
  onView?: (view: PcbView) => void;
  onModified: (modified: boolean) => void;
  onBusy: (busy: boolean) => void;
  onActivate: () => void;
  onClose: () => void;
}

export function PcbDesign({ initial, active, visible, closeRequest, detached = false, execute = pcbDesign,
  onView, onModified, onBusy, onActivate, onClose }: Props)
{
  const [view, setView] = useState(initial);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const pending = useRef(false);
  const pane = useRef<HTMLElement>(null);
  const focused = active && visible;
  useLayoutEffect(() => onModified(view.dirty), [view.dirty, onModified]);
  useLayoutEffect(() => onBusy(busy), [busy, onBusy]);

  // Focus the active tab on entry. A slow command completing in a background
  // pane must leave the user in the editor they switched to.
  useLayoutEffect(() =>
  {
    if (!focused || document.querySelector("dialog[open]")) { return; }
    const root = pane.current;
    if (!root || root.contains(document.activeElement)) { return; }
    const first = root.querySelector<HTMLElement>('[data-command="select"]:enabled, input[type=radio]:checked:enabled')
      ?? root.querySelector<HTMLElement>(".pcb-board, .pcb-wizard");
    (first ?? root).focus({ preventScroll: true });
  }, [focused, !!view.layout, !!view.forward]);

  async function send(request: Request, current = view)
  {
    if (pending.current) { return; }
    if (detached && request.kind === "close") { onClose(); return; }
    pending.current = true;
    setBusy(true);
    setError("");
    try
    {
      const result = await execute({ ...request, session: current.session, revision: current.revision });
      if (result) { setView(result); onView?.(result); return result; }
      if (request.kind === "close") { onClose(); }
      else { setError("The PCB session closed unexpectedly."); }
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; setBusy(false); }
  }

  function close()
  {
    if (pending.current || confirm) { return; }
    // The host owns the session. Returning its view must not discard a proposal or prompt to save the board.
    if (detached) { onClose(); return; }
    if (!focused && (view.dirty || view.proposal)) { onActivate(); }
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
  const consumed = useRef(closeRequest);
  useEffect(() =>
  {
    if (consumed.current === closeRequest) { return; }
    consumed.current = closeRequest;
    latestClose.current();
  }, [closeRequest]);
  useEffect(() =>
  {
    if (detached) { return; }
    const unsubscribe = onPcbExit(() => latestClose.current()).catch(why => setError(String(why)));
    return () => { void unsubscribe.then(stop => stop?.()); };
  }, [detached]);
  useEffect(() =>
  {
    if (detached || !view.dirty) { return; }
    function warn(event: BeforeUnloadEvent) { event.preventDefault(); event.returnValue = ""; }
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [detached, view.dirty]);

  const props = { view, busy, error: confirm ? "" : error, close, send, active: focused };
  return <>
    <section ref={pane} role="region" aria-label="PCB Design" className="pcb-design-pane" hidden={!visible}
      aria-busy={busy} tabIndex={-1} onKeyDown={event => event.stopPropagation()}>
      {view.layout ? <Board {...props} layout={view.layout} /> : <Wizard {...props} />}
    </section>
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
