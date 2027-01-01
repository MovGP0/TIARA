import { useEffect, useEffectEvent, useId, useReducer, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { Icon } from "../Icon";
import { FlowSession } from "../wasm.ts";
import { editorFont } from "../python-shell/EditorSettings";
import { flowchart, type FlowRequest, type FlowView, type Leave } from "./bridge";
import "../shared/source-code.css";
import "./flowchart.css";

export function FlowchartIcon() {
  return <svg className="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect x="7" y="2" width="10" height="5" rx="2.5" />
    <path d="M12 7v3l5 4-5 4-5-4 5-4m0 8v4m5-8h4v8h-4" />
  </svg>;
}

interface Props {
  view: FlowView;
  active: boolean;
  visible: boolean;
  request?: Leave;
  canApply: boolean;
  runCircuit: <T>(action: () => Promise<T>) => Promise<T>;
  onChange: (view: FlowView) => void;
  onBusy: (busy: boolean) => void;
  onDraft: (dirty: boolean) => void;
  flushDraft: () => Promise<void>;
  onClose: () => void;
}

interface FlowResponse {
  draft: boolean | null;
  closed: boolean;
  request: FlowRequest | null;
  linked: boolean;
  flush: boolean;
}

interface Presentation {
  editor: { saveLabel: string; busy: boolean };
  diagram: object;
  code: object;
  inspector: object | null;
  prompt: string | null;
}

export function FlowchartEditor({ view, active, visible, request, canApply, runCircuit, onChange, onBusy, onDraft, flushDraft, onClose }: Props) {
  const [session] = useState(() => new FlowSession(JSON.stringify(view)));
  const [font] = useState(editorFont);
  const id = useId();
  const [, refresh] = useReducer(value => value + 1, 0);
  const lastRequest = useRef(request);
  const model: Presentation = JSON.parse(session.snapshot(canApply));

  // Rust advances the revision and validates each edit before issuing the next
  // request. Forward the original reply to retain the native circuit snapshot.
  async function perform(result?: string) {
    if (!result) return;
    let response: FlowResponse = JSON.parse(result);
    if (response.draft !== null) onDraft(response.draft);
    refresh();
    if (!response.request) return;
    onBusy(true);
    try {
      while (response.request) {
        const next: FlowRequest = response.request;
        if (response.flush) await flushDraft();
        const reply: FlowView | null = await (response.linked ? runCircuit(() => flowchart(next)) : flowchart(next));
        response = JSON.parse(session.replied(JSON.stringify(reply)));
        if (response.closed) { onClose(); return; }
        if (reply) onChange(reply);
        // A replacement session clears its own guard in useFlowchart.
        if (response.draft !== null && reply?.session === view.session) onDraft(response.draft);
        refresh();
      }
    } catch (reason) {
      session.rejected(reason instanceof Error ? reason.message : String(reason));
      refresh();
    } finally { onBusy(false); }
  }

  function send(command: unknown) {
    void perform(session.command(JSON.stringify(command), canApply));
  }
  useEffect(() => {
    if (request && request !== lastRequest.current) {
      lastRequest.current = request;
      send(request);
    }
  }, [request]);
  const keys = useEffectEvent((event: KeyboardEvent) => {
    if (active && visible && !document.querySelector("dialog[open]")) {
      void perform(session.shortcut(event, canApply));
    }
  });
  useEffect(() => {
    // Capture before the nested inspector or code pane isolates slot events.
    const listener = (event: KeyboardEvent) => keys(event);
    window.addEventListener("keydown", listener, true);
    return () => window.removeEventListener("keydown", listener, true);
  }, []);

  return <Rsx view="FlowchartEditor" send={send} snapshot={model.editor}
    slots={{
      open: <Icon name="open" />, save: <Icon name="save" />, undo: <Icon name="undo" />,
      redo: <Icon name="redo" />, close: <Icon name="close" />,
      diagram: <Rsx key={view.session} view="FlowDiagram" send={send} snapshot={{ ...model.diagram, id }} />,
      inspector: model.inspector && <Rsx view="FlowInspector" send={send} snapshot={model.inspector} />,
      code: <Rsx view="FlowGeneratedCode" snapshot={{ ...model.code, font }}
        send={(format: "asm" | "lst" | "hex") => send({ type: "export", format })} />,
      prompt: model.prompt && <Dialog title="Save flowchart changes?" busy={model.editor.busy} error="" showHelp={false}
        helpAvailable={false} submitLabel={model.editor.saveLabel} submitDisabled={!canApply}
        onCancel={() => send({ type: "cancel" })} onSubmit={() => send({ type: "confirm", save: true })}
        actions={<button type="button" onClick={() => send({ type: "confirm", save: false })}>Discard</button>}>
        {model.prompt}
      </Dialog>,
    }} />;
}
