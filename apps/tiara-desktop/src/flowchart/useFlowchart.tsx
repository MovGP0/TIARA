import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import type { Snapshot } from "../types";
import type { EditorPanel } from "../docking/DockSpace";
import { FlowchartEditor, FlowchartIcon } from "./FlowchartEditor";
import { flowchart, onFlowchartExit, setFlowchartDraft, type FlowView, type Leave } from "./bridge";

export function useFlowchart(
  circuit: Snapshot, activate: () => void, closed: () => void, report: (reason: string) => void,
  runCircuit: <T>(action: () => Promise<T>) => Promise<T>, onCircuit: (snapshot: Snapshot) => void,
) {
  const [view, setView] = useState<FlowView>();
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState(false);
  const [request, replace] = useState<Leave>();
  const opening = useRef(false);
  const writes = useRef(Promise.resolve());
  const dirty = draft || !!view?.dirty;
  const session = view?.session;

  const owner = useRef(session);
  useLayoutEffect(() => { owner.current = session; }, [session]);
  const onDraft = useCallback((value: boolean) => {
    if (!session) { return; }
    setDraft(value);
    writes.current = writes.current.then(() => {
      if (owner.current === session) { return setFlowchartDraft(session, value); }
    }).catch(reason => { if (owner.current === session) { report(String(reason)); } });
  }, [session, report]);

  function close() {
    if (busy || !view || document.querySelector("dialog[open]")) { return; }
    activate();
    replace({ type: "close", discard: false });
  }
  const exit = useEffectEvent(close);
  useEffect(() => {
    if (!session) { return; }
    const stop = onFlowchartExit(exit).catch(reason => report(String(reason)));
    return () => { void stop.then(unsubscribe => unsubscribe?.()); };
  }, [session, report]);
  useEffect(() => {
    if (!dirty) { return; }
    function warn(e: BeforeUnloadEvent) { e.preventDefault(); e.returnValue = ""; }
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);

  const id = circuit.mcuFlowchart;
  const linkedHere = view?.link && view.link.owner === circuit.interactiveOwner && id === view.link.id;
  async function open() {
    if (opening.current || busy) { return; }
    const action: Leave = id != null && circuit.interactiveOwner
      ? { type: "openMcu", owner: circuit.interactiveOwner, id, discard: false }
      : { type: "new", discard: false };
    if (view) {
      activate();
      // Re-read a clean MCU when explicitly opened again. The schematic may have been undone.
      if (action.type === "openMcu" && !(linkedHere && dirty)) { replace(action); }
      return;
    }
    opening.current = true;
    setBusy(true);
    try {
      const initial = await flowchart({ session: null, revision: 0, action });
      if (initial) { setView(initial); activate(); }
    } catch (reason) { report(String(reason)); }
    finally { setBusy(false); opening.current = false; }
  }

  const panel: EditorPanel | undefined = view && {
    id: "flowchart", name: view.name, icon: <FlowchartIcon />, modified: dirty, busy,
    onClose: close,
    render: props => <FlowchartEditor {...props} view={view} request={request}
      canApply={!view.link || !!linkedHere} runCircuit={runCircuit}
      onBusy={setBusy} onChange={next => {
        if (next.session !== view.session) { setDraft(false); }
        const { updatedCircuit, ...chart } = next;
        if (updatedCircuit) { onCircuit(updatedCircuit); }
        setView(chart);
      }}
      onDraft={onDraft} flushDraft={() => writes.current}
      onClose={() => {
        setView(undefined); setBusy(false); setDraft(false); replace(undefined); closed();
      }} />,
  };
  return { panel, open, busy };
}
