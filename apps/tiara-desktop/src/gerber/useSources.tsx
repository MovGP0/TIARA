import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import * as bridge from "../bridge";
import type { EditorPanel } from "../docking/DockSpace";
import { Dialog } from "../shared/Dialog";
import { SourceEditor, type BufferInfo, type BufferStatus } from "./SourceEditor";
import type { GerberPreview } from "./types";

export type SourceId = `gerber-source-${number}`;
export function isSource(id?: string): id is SourceId { return !!id && /^gerber-source-(-1|\d+)$/.test(id); }
const sourceId = (index: number): SourceId => `gerber-source-${index}`;
interface OpenFile extends BufferInfo, BufferStatus { closeRequest: number }

export function useSources(preview: GerberPreview | null, draw: Dispatch<SetStateAction<GerberPreview | null>>,
  activate: (id: SourceId | "gerber") => void, active: string | undefined, report: (reason: string) => void,
  closeViewer: () => void) {
  const [files, setFiles] = useState<OpenFile[]>([]);
  const [confirm, setConfirm] = useState(false);
  const session = preview?.session;
  const owner = useRef(session);
  const pending = useRef(new Set<string>());
  const dirty = files.some(file => file.dirty || !file.ready);
  const busy = files.some(file => file.busy);
  const writes = useRef(Promise.resolve());
  const guarded = useRef(false);
  useLayoutEffect(() => { owner.current = session; }, [session]);
  useLayoutEffect(() => {
    if (!session) { guarded.current = false; return; }
    if (guarded.current === dirty) { return; }
    guarded.current = dirty;
    writes.current = writes.current.then(() => bridge.setGerberDirty(session, dirty))
      .catch(why => { if (owner.current === session) { report(String(why)); } });
  }, [session, dirty]);

  function update(index: number, patch: Partial<OpenFile>) {
    setFiles(all => all.map(file => file.index === index ? { ...file, ...patch } : file));
  }
  function requestClose(file: OpenFile) {
    if (file.busy) { return; }
    if (file.dirty || !file.ready) { activate(sourceId(file.index)); }
    update(file.index, { closeRequest: file.closeRequest + 1 });
  }
  const exit = useEffectEvent(() => {
    const file = files.find(item => item.dirty || !item.ready);
    if (file && !document.querySelector("dialog[open]")) { requestClose(file); }
  });
  useEffect(() => {
    if (!dirty) { return; }
    const stop = bridge.onGerberExit(exit).catch(why => report(String(why)));
    function warn(e: BeforeUnloadEvent) { e.preventDefault(); e.returnValue = ""; }
    window.addEventListener("beforeunload", warn);
    return () => { window.removeEventListener("beforeunload", warn); void stop.then(unsubscribe => unsubscribe?.()); };
  }, [dirty, report]);

  async function open(index: number) {
    if (!preview || !session || confirm) { return; }
    const id = sourceId(index);
    if (files.some(file => file.index === index)) { activate(id); return; }
    const key = session + "/" + index;
    if (pending.current.has(key)) { return; }
    pending.current.add(key);
    try {
      const layer = preview.layers[index];
      const job = index === -1 && preview.jobText;
      if (!job && !layer) { throw new Error("Missing fabrication layer."); }
      const result = job ? { text: job, revision: 0 } : await bridge.readGerberSource(session, index);
      if (owner.current !== session) { return; }
      const file: OpenFile = { index, ...result, name: job ? "Job.gbrjob" : layer.name,
        language: job ? "json" : layer.kind === "drill" ? "excellon" : "gerber",
        ready: true, dirty: false, busy: false, closeRequest: 0 };
      setFiles(all => [...all, file]);
      activate(id);
    } catch (reason) { if (owner.current === session) { report(String(reason)); } }
    finally { pending.current.delete(key); }
  }

  function closeAll() {
    owner.current = undefined;
    setConfirm(false);
    setFiles([]);
    closeViewer();
  }
  const panels: EditorPanel[] = !session ? [] : files.map(file => {
    const id = sourceId(file.index);
    return {
      id, name: file.name, icon: <b aria-hidden="true">&lt;/&gt;</b>,
      modified: file.dirty, busy: file.busy, onClose: () => requestClose(file),
      render: ({ active: focused }) => <SourceEditor session={session} file={file} active={focused}
        closeRequest={file.closeRequest} onStatus={status => update(file.index, status)}
        onDraw={geometry => draw(current => current?.session === session ? { ...current,
          layers: current.layers.map((layer, i) => i === file.index ? { ...layer, geometry } : layer) } : current)}
        onClose={() => {
          setFiles(all => all.filter(item => item.index !== file.index));
          if (active === id) {
            const next = files.find(item => item.index !== file.index);
            activate(next ? sourceId(next.index) : "gerber");
          }
        }} />,
    };
  });
  return {
    panels, open, busy,
    close: () => { if (!busy) { if (dirty) { setConfirm(true); } else { closeAll(); } } },
    exportLayer: (owner: string, index: number) => {
      if (files.some(file => file.index === index && !file.ready)) {
        return Promise.reject(new Error("Correct the source or wait for the preview to finish before exporting."));
      }
      return bridge.exportGerberLayer(owner, index);
    },
    dialog: confirm && <Dialog title="Discard unsaved layer changes?" busy={busy} error="" showHelp={false}
      helpAvailable={false} onSubmit={closeAll} submitLabel="Discard and close" initialFocus="button[type=button]"
      onCancel={() => setConfirm(false)}>
      Closing Gerber Viewer will also close all source tabs. These files have unsaved changes.
      <ul>{files.filter(file => file.dirty || !file.ready).map(file => <li key={file.index}>{file.name}</li>)}</ul>
    </Dialog>,
  };
}
