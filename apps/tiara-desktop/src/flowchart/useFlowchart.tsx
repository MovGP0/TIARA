import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import type { EditorPanel } from "../docking/DockSpace";
import { FlowchartEditor, FlowchartIcon } from "./FlowchartEditor";
import { flowchart, onFlowchartExit, setFlowchartDraft, type FlowView } from "./bridge";

export function useFlowchart(activate: () => void, closed: () => void, report: (reason: string) => void) {
  const [view, setView] = useState<FlowView>();
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState(false);
  const [closeRequest, requestClose] = useState(0);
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
    requestClose(n => n + 1);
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

  async function open() {
    if (view) { activate(); return; }
    if (opening.current) { return; }
    opening.current = true;
    setBusy(true);
    try {
      const initial = await flowchart(null, { type: "new", discard: false });
      if (initial) { setView(initial); activate(); }
    } catch (reason) { report(String(reason)); }
    finally { setBusy(false); opening.current = false; }
  }

  const panel: EditorPanel | undefined = view && {
    id: "flowchart", name: view.name, icon: <FlowchartIcon />, modified: dirty, busy,
    onClose: close,
    render: props => <FlowchartEditor {...props} view={view} closeRequest={closeRequest}
      onBusy={setBusy} onChange={next => {
        if (next.session !== view.session) { setDraft(false); }
        setView(next);
      }}
      onDraft={onDraft} flushDraft={() => writes.current}
      onClose={() => {
        setView(undefined); setBusy(false); setDraft(false); requestClose(0); closed();
      }} />,
  };
  return { panel, open, busy };
}
