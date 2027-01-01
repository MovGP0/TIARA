import { Rsx } from "../instruments/Rsx";
import { useEffect, useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { FpgaProjectAction, FpgaProjectFiles, FpgaProjectInfo, FpgaTarget } from "./types";
import "./fpga-project.css";

interface DraftEvent {
  type: "DraftEvent";
  title: string;
  submit: string;
  draft: { entity: string; locations: string[]; target: FpgaTarget };
}

interface Props
{
  info: FpgaProjectInfo;
  onAction: (action: Exclude<FpgaProjectAction, { type: "open" }>) => Promise<FpgaProjectFiles | null>;
  onClose: (files?: FpgaProjectFiles, error?: string) => void;
}

export function FpgaProjectDialog({ info, onAction, onClose }: Props)
{
  const [editor, setEditor] = useState<DraftEvent>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  const returnFocus = useRef<HTMLElement | null>(null);
  const id = useId();

  useEffect(() =>
  {
    if (!busy) { returnFocus.current?.focus({ preventScroll: true }); }
  }, [busy]);

  async function finish(type: "save" | "cancel")
  {
    if (running.current) { return; }
    returnFocus.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      const session = info.session;
      if (type === "cancel")
      {
        await onAction({ type, session });
        onClose();
        return;
      }
      if (!editor) { return; }
      const result = await onAction({ type, session, ...editor.draft });
      // The session stays open if the user skipped every file.
      if (result) { onClose(result); }
    }
    catch (reason)
    {
      const message = reason instanceof Error ? reason.message : String(reason);
      if (type === "cancel") { onClose(undefined, message); }
      else { setError(message); }
    }
    finally
    {
      running.current = false;
      setBusy(false);
    }
  }

  return <Dialog title={editor?.title ?? "FPGA project"} className="fpga-project" busy={busy} error={error}
    showHelp={false} helpAvailable={false} initialFocus="[data-fpga-entity]" submitDisabled={!editor}
    submitLabel={editor?.submit} onSubmit={() => void finish("save")} onCancel={() => void finish("cancel")}>
    <Rsx key={info.session} view="FpgaProjectDialog" snapshot={{ id, ...info }} send={(event: DraftEvent) => setEditor(event)} />
  </Dialog>;
}

export function FpgaSaved({ files, onDismiss }: { files: FpgaProjectFiles; onDismiss: () => void })
{
  return <Rsx view="FpgaSaved" snapshot={files} send={onDismiss} />;
}
