import { useEffect, useRef, useState } from "react";
import { saveGerberSource, updateGerberSource } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { useSourceText, type InkQuery } from "./SourceText";
import { Rsx } from "../instruments/Rsx";
import type { GerberLayer } from "./types";
import "./source-editor.css";

export interface BufferInfo {
  index: number;
  name: string;
  language: "gerber" | "excellon" | "json";
  text: string;
  revision: number;
}
export interface BufferStatus {
  dirty: boolean;
  busy: boolean;
  ready: boolean;
}
interface Props {
  session: string;
  file: BufferInfo;
  active: boolean;
  closeRequest: number;
  onClose: () => void;
  onStatus: (status: BufferStatus) => void;
  onDraw: (geometry: GerberLayer["geometry"]) => void;
}

type Status = BufferStatus & { error: string; confirm: boolean };
type EditorCommand = "mounted" | "save" | "close" | { status: Status } | { highlight: InkQuery }
  | { check: { generation: number; bytes: string; delay: number } };
type EditorEvent = "cancel" | "discard" | "saveClose" | { checked: { generation: number; error?: string } }
  | { saved: { path?: string | null; error?: string } };

export function SourceEditor(props: Props) {
  return <Editor key={JSON.stringify([props.session, props.file.index])} {...props} />;
}

function Editor({ session, file, active, closeRequest, onClose, onStatus, onDraw }: Props) {
  const { index, name, language } = file;
  const source = useSourceText(language, active);
  const [status, setStatus] = useState<Status>({ dirty: false, busy: false, ready: true, error: "", confirm: false });
  const [event, setEvent] = useState<{ sequence: number; value: EditorEvent }>();
  const notify = (value: EditorEvent) => setEvent(last => ({ sequence: (last?.sequence ?? 0) + 1, value }));
  const current = useRef(0);
  const revision = useRef(file.revision);
  const queue = useRef(Promise.resolve());
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => { current.current = -1; clearTimeout(timer.current); }, []);

  function send(command: EditorCommand) {
    if (command === "mounted") { source.mount(); }
    else if (command === "close") { onClose(); }
    else if (command === "save") {
      void saveGerberSource(session, index, revision.current).then(
        saved => notify({ saved: { path: saved } }), reason => notify({ saved: { error: String(reason) } }));
    }
    else if ("status" in command) {
      const { dirty, busy, ready } = command.status;
      setStatus(command.status);
      onStatus({ dirty, busy, ready });
    }
    else if ("highlight" in command) { source.highlight(command.highlight); }
    else {
      const { generation, bytes, delay } = command.check;
      current.current = generation;
      clearTimeout(timer.current);
      timer.current = window.setTimeout(() => {
        // Even a superseded parse advances native ownership. Only the latest one can draw.
        queue.current = queue.current.then(async () => {
          if (current.current !== generation) { return; }
          try {
            const result = await updateGerberSource(session, index, revision.current, bytes);
            revision.current = result.revision;
            if (current.current !== generation) { return; }
            onDraw(result.geometry);
            notify({ checked: { generation } });
          } catch (reason) {
            if (current.current === generation) { notify({ checked: { generation, error: String(reason) } }); }
          }
        });
      }, delay);
    }
  }

  return <>
    <Rsx<EditorCommand> view="GerberSourceEditor" send={send}
      snapshot={{ name, language, closeRequest, event, initial: source.mounted ? undefined : file.text, ...source.snapshot }} />
    {status.confirm && <Dialog title={"Save changes to " + name + "?"} busy={status.busy} error={status.error}
      helpAvailable={false} showHelp={false} onCancel={() => notify("cancel")} submitLabel="Save As…"
      submitDisabled={!status.ready} onSubmit={() => notify("saveClose")}
      actions={<button type="button" disabled={status.busy} onClick={() => notify("discard")}>Discard</button>}>
      Discard restores the last saved source and drawing for this layer.
    </Dialog>}
  </>;
}
