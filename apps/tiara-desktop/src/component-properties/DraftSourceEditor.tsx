import { useEffect, useRef, useState } from "react";
import { previewDraftSource } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { GeneratorPreview } from "../types";
import "./signal-editor.css";
import "./draft-source-editor.css";

interface Props {
  session: string; value: string; unit: "V" | "A"; helpAvailable: boolean;
  onAccept: (value: string) => void; onCancel: () => void; onHelp: () => void;
}

type PreviewQuery = { value: string; duration: string };
type PreviewResponse = { query: PreviewQuery } & ({ preview: GeneratorPreview } | { error: string });
type EditorUpdate = { query: PreviewQuery | null; accepted: string | null; error: string };
type EditorCommand = "Focus" | { Update: EditorUpdate };

export function DraftSourceEditor(props: Props) {
  return <Editor key={JSON.stringify([props.session, props.value, props.unit])} {...props} />;
}

function Editor({ session, value, unit, helpAvailable, onAccept, onCancel, onHelp }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<EditorUpdate>(
    { query: null, accepted: null, error: "" });
  const [response, setResponse] = useState<PreviewResponse>();
  const source = state.query?.value;
  const duration = state.query?.duration;

  useEffect(() => {
    if (source === undefined || duration === undefined) { return; }
    const query = { value: source, duration };
    let active = true;
    const timer = window.setTimeout(() => {
      void previewDraftSource(session, source, duration).then(
        preview => { if (active) { setResponse({ query, preview }); } },
        reason => { if (active) { setResponse({ query, error: String(reason) }); } }
      );
    }, 100);
    return () => { active = false; window.clearTimeout(timer); };
  }, [session, source, duration]);

  function send(command: EditorCommand) {
    if (command === "Focus") { host.current?.querySelector("select")?.focus(); }
    else { setState(command.Update); }
  }

  return <Dialog title="Signal Editor" className="signal-editor" busy={false} submitDisabled={state.accepted === null}
    error={state.error} onCancel={onCancel} onSubmit={() => { if (state.accepted !== null) { onAccept(state.accepted); } }}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="select">
    <div ref={host} style={{ display: "contents" }}>
      <Rsx view="DraftSourceEditor" snapshot={{ value, unit, response }} send={send} />
    </div>
  </Dialog>;
}
