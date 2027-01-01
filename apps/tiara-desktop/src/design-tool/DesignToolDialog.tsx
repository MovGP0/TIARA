import { useLayoutEffect, useRef, useState } from "react";
import { openNumericalFormat, previewDesignTool, type NumericalInfo } from "../bridge";
import { NumericalFormatDialog } from "../interpreter/NumericalFormatDialog";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import type { DesignPreview, DesignProcedure, DesignSession } from "./types";
import "./design-tool.css";

interface Props
{
  initial: DesignSession;
  busy: boolean;
  onApply: (session: DesignSession, run: boolean) => Promise<DesignSession | null>;
  onClose: () => void;
}

type DesignCommand = { kind: "edit"; procedure: DesignProcedure } | { kind: "format" };

export function DesignToolDialog(props: Props)
{
  return <DesignEditor key={props.initial.owner} {...props} />;
}

function DesignEditor({ initial, busy, onApply, onClose }: Props)
{
  const session = useRef(initial);
  const [accepted, setAccepted] = useState({ ...initial, revision: 0 });
  const [preview, setPreview] = useState<DesignPreview | null>(null);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [numerical, setNumerical] = useState<NumericalInfo>();
  const locked = busy || pending || !!numerical;
  const inFlight = useRef(false);
  const focus = useRef<HTMLElement | null>(null);

  // The shared dialog disables its fieldset while waiting for the desktop,
  // so restore the current cell for the next edit or keyboard run.
  useLayoutEffect(() =>
  {
    if (!locked && focus.current)
    {
      focus.current.focus();
      focus.current = null;
    }
  }, [locked]);

  function send(command: DesignCommand)
  {
    if (command.kind === "format") { void submit("format"); return; }
    session.current = { ...session.current, procedure: command.procedure };
    setPreview(null);
    setApplied(false);
    setError("");
  }

  async function submit(action: "preview" | "run" | "save" | "format")
  {
    if (locked || inFlight.current) { return; }
    inFlight.current = true;
    focus.current = document.activeElement as HTMLElement;
    setPending(true);
    setError("");
    try
    {
      if (action === "format") { setNumerical(await openNumericalFormat(session.current.owner)); return; }
      setApplied(false);
      setPreview(null);
      if (action === "preview") { setPreview(await previewDesignTool(session.current)); }
      else
      {
        const next = await onApply(session.current, action === "run");
        if (next)
        {
          session.current = next;
          setAccepted(previous => ({ ...next, revision: previous.revision + 1 }));
          setApplied(true);
        }
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { inFlight.current = false; setPending(false); }
  }

  return <><Dialog title="Design Tool" className="design-tool" busy={locked} error={error}
    showHelp={false} helpAvailable={false} onCancel={onClose} submitLabel="Save & Close" onSubmit={() => void submit("save")}
    initialFocus={initial.procedure.inputs.length ? ".design-value" : ".design-title"}
    onKeyDown={event =>
    {
      if (event.nativeEvent.isComposing) { return; }
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); }
      if (event.key !== "F9" || event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) { return; }
      event.preventDefault();
      if (!event.repeat) { void submit("run"); }
    }}
    actions={<>
      <button type="button" disabled={locked} onClick={() => void submit("preview")}>Preview</button>
      <button type="button" className="design-run" disabled={locked} aria-keyshortcuts="F9"
        onClick={() => void submit("run")}>Run <kbd>F9</kbd></button>
    </>}>
    <Rsx<DesignCommand> view="DesignToolDialog" send={send}
      snapshot={{ ...accepted, original: initial.procedure, preview, applied }} />
  </Dialog>
  {numerical && <NumericalFormatDialog initial={numerical} owner={accepted.owner}
    onChanged={() => setPreview(null)} onClose={() => setNumerical(undefined)} />}</>;
}
