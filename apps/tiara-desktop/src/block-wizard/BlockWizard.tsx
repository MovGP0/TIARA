import { useEffect, useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import "./block-wizard.css";

export type BlockSpec = { name: string; top: string; right: string; bottom: string; left: string };

interface Props
{
  initialName: string;
  editing?: { spec: BlockSpec; kind: "macro" | "block" };
  onPreview: (spec: BlockSpec) => Promise<ModelPreview>;
  onPlace: (spec: BlockSpec) => Promise<void>;
  onCancel: () => void;
}

type DialogCommand = { kind: "dialog"; label: string; disabled: boolean; action: "skip" | "back" | null };
type BlockCommand = DialogCommand
  | { kind: "preview"; spec: BlockSpec; revision: number; immediate: boolean }
  | { kind: "cancel"; clear: boolean }
  | { kind: "place"; spec: BlockSpec };
type BlockEvent =
  | { kind: "submit" | "skip" | "back" }
  | { kind: "response"; revision: number; error: string };

export function BlockWizard(props: Props)
{
  return <BlockSession key={JSON.stringify([props.initialName, props.editing])} {...props} />;
}

function BlockSession({ initialName, editing, onPreview, onPlace, onCancel }: Props)
{
  const id = useId();
  const [dialog, setDialog] = useState<DialogCommand>({
    kind: "dialog", label: editing ? "Apply" : "OK", disabled: true, action: editing ? null : "skip",
  });
  const [event, setEvent] = useState<{ sequence: number; event: BlockEvent | null }>({ sequence: 0, event: null });
  const [preview, setPreview] = useState<ModelPreview | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const placing = useRef(false);
  const request = useRef(0);
  const timer = useRef<number | undefined>(undefined);

  function notify(next: BlockEvent)
  {
    setEvent(previous => ({ sequence: previous.sequence + 1, event: next }));
  }

  function cancelPreview()
  {
    request.current += 1;
    window.clearTimeout(timer.current);
  }
  useEffect(() => cancelPreview, []);

  function send(command: BlockCommand)
  {
    if (command.kind === "dialog") { setDialog(command); return; }
    if (placing.current) return;
    cancelPreview();
    setError("");
    if (command.kind === "cancel") { if (command.clear) setPreview(null); return; }
    const token = request.current;
    if (command.kind === "place")
    {
      placing.current = true;
      setBusy(true);
      void onPlace(command.spec).catch(problem => {
        if (token === request.current) setError(problem instanceof Error ? problem.message : String(problem));
      }).finally(() => {
        placing.current = false;
        if (token === request.current) setBusy(false);
      });
      return;
    }
    const run = async () => {
      try {
        const data = await onPreview(command.spec);
        if (token !== request.current) return;
        setPreview(data);
        notify({ kind: "response", revision: command.revision, error: "" });
      } catch (problem) {
        if (token !== request.current) return;
        const message = problem instanceof Error ? problem.message : String(problem);
        if (command.immediate) setError(message);
        else setPreview(null);
        notify({ kind: "response", revision: command.revision, error: message });
      }
    };
    if (command.immediate) void run();
    else timer.current = window.setTimeout(run, 150);
  }

  const action = dialog.action;
  return <Dialog title={editing ? "Edit Symbol" : "Block Wizard"} className="block-wizard" busy={busy} error={error}
    helpAvailable={false} showHelp={false} initialFocus=".block-wizard-name input"
    actions={action && <button type="button" className={`block-wizard-${action}`} disabled={busy}
      onClick={() => notify({ kind: action })}>{action === "skip" ? "Skip Wizard" : "Back"}</button>}
    submitLabel={dialog.label} submitDisabled={dialog.disabled} onSubmit={() => notify({ kind: "submit" })} onCancel={onCancel}
    onKeyDown={e => {
      if (e.target instanceof HTMLTextAreaElement && e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        e.target.form?.requestSubmit();
      }
    }}>
    <Rsx<BlockCommand> view="BlockWizard" snapshot={{ id, initialName, editing, ...event }} send={send}
      slots={{ preview: preview && <SymbolPreview part={preview.part} symbol={preview.symbol} native={false} /> }} />
  </Dialog>;
}
