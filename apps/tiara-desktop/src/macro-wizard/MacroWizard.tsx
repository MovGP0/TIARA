import { useEffect, useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { SourceCode } from "../shared/SourceCode";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import { Rsx } from "../instruments/Rsx";
import { MacroWizardSession } from "../wasm.ts";
import type { MacroRequest, MacroShape, MacroSource, WizardProps } from "./types";
import "./macro-wizard.css";

type WizardResponse = {
  view: { step: number; busy: boolean; hdl: "vhdl" | "verilog" | null; preview: boolean };
  error: string; label: string; disabled: boolean; excerpt: string;
  source: MacroRequest | null;
  symbols: { token: string; choice: number; generation: number } | null;
  finish: string | null;
  previewKey: string | null;
};
type WizardEvent =
  | { type: "submit" | "back" | "saved" }
  | { type: "edit"; command: unknown }
  | { type: "failed"; message: string }
  | { type: "source"; source: MacroSource | null }
  | { type: "symbols"; generation: number; list: MacroShape[]; error: string }
  | { type: "preview"; key: string; error: string };

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function MacroWizard({ onSource, onShapes, onPreview, onFinish, onCancel }: WizardProps)
{
  const id = useId();
  const [session] = useState(() => new MacroWizardSession(id));
  const [state, update] = useState<WizardResponse>(() => JSON.parse(session.dispatch('{"type":"start"}')));
  const [preview, setPreview] = useState<ModelPreview>();
  const live = useRef(true);
  useEffect(() => () => { live.current = false; session.free(); }, [session]);

  function send(event: WizardEvent) {
    if (!live.current) return;
    const next: WizardResponse = JSON.parse(session.dispatch(JSON.stringify(event)));
    update(next);
    const failed = (reason: unknown) => send({ type: "failed", message: message(reason) });
    if (next.source) void onSource(next.source).then(source => send({ type: "source", source }), failed);
    if (next.finish) void onFinish(JSON.parse(next.finish)).then(() => send({ type: "saved" }), failed);
    if (next.symbols) {
      const { token, choice, generation } = next.symbols;
      void onShapes(token, choice).then(
        list => send({ type: "symbols", generation, list, error: "" }),
        reason => send({ type: "symbols", generation, list: [], error: message(reason) }),
      );
    }
  }

  const { previewKey, view } = state;
  useEffect(() => {
    if (!previewKey) return;
    let current = true;
    const timer = setTimeout(() => {
      void onPreview(JSON.parse(previewKey)).then(data => {
        if (!current) return;
        setPreview(data);
        send({ type: "preview", key: previewKey, error: "" });
      }, reason => {
        if (current) send({ type: "preview", key: previewKey, error: message(reason) });
      });
    }, 150);
    return () => { current = false; clearTimeout(timer); };
  }, [previewKey, onPreview]);

  return <Dialog title="New Macro Wizard" className="macro-wizard" busy={view.busy} error={state.error}
    helpAvailable={false} showHelp={false} initialFocus=".macro-wizard-browse" submitLabel={state.label}
    submitDisabled={state.disabled} onSubmit={() => send({ type: "submit" })} onCancel={onCancel}
    actions={view.step > 0 && <button type="button" disabled={view.busy} onClick={() => send({ type: "back" })}>Back</button>}>
    <Rsx view="MacroWizard" send={command => send({ type: "edit", command })} snapshot={view}
      slots={{
        excerpt: <SourceCode language={view.hdl ?? "spice"} className={view.step === 2 && view.hdl ? "macro-hdl" : undefined}
          aria-label="Source excerpt" tabIndex={0}>{state.excerpt}</SourceCode>,
        preview: view.preview && preview && <SymbolPreview part={preview.part} symbol={preview.symbol} native={false} />,
      }} />
  </Dialog>;
}
