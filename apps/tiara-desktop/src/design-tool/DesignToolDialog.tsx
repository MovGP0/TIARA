import { useLayoutEffect, useRef, useState } from "react";
import { previewDesignTool } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { DesignInput, DesignPreview, DesignProcedure, DesignSession } from "./types";
import "./design-tool.css";

interface Props
{
  initial: DesignSession;
  busy: boolean;
  onApply: (session: DesignSession, run: boolean) => Promise<DesignSession | null>;
  onClose: () => void;
}

const columns = ["name", "value", "min", "max"] as const;

export function DesignToolDialog({ initial, busy, onApply, onClose }: Props)
{
  const [session, setSession] = useState(initial);
  const { procedure } = session;
  const [expanded, setExpanded] = useState(!initial.procedure.code.trim());
  const [preview, setPreview] = useState<DesignPreview | null>(null);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const locked = busy || pending;
  const inFlight = useRef(false);
  const focus = useRef<HTMLElement | null>(null);
  const rows = useRef<HTMLTableSectionElement>(null);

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

  function change(update: Partial<DesignProcedure>)
  {
    setSession({ ...session, procedure: { ...procedure, ...update } });
    setPreview(null);
    setApplied(false);
    setError("");
  }

  function editInput(index: number, field: keyof DesignInput, value: string)
  {
    change({ inputs: procedure.inputs.map((row, i) => i === index ? { ...row, [field]: value } : row) });
  }

  function addRow()
  {
    change({ inputs: [...procedure.inputs, { name: "", value: "", min: "", max: "" }] });
    requestAnimationFrame(() => rows.current?.lastElementChild?.querySelector("input")?.focus());
  }

  async function submit(action: "preview" | "run" | "save")
  {
    if (locked || inFlight.current) { return; }
    inFlight.current = true;
    focus.current = document.activeElement as HTMLElement;
    setPending(true);
    setError("");
    setApplied(false);
    setPreview(null);
    try
    {
      if (action === "preview") { setPreview(await previewDesignTool(session)); }
      else
      {
        const next = await onApply(session, action === "run");
        if (next)
        {
          setSession(next);
          setApplied(true);
        }
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { inFlight.current = false; setPending(false); }
  }

  return <Dialog title="Design Tool" className="design-tool" busy={locked} error={error}
    showHelp={false} helpAvailable={false} onCancel={onClose} submitLabel="Save & Close" onSubmit={() => void submit("save")}
    initialFocus={procedure.inputs.length ? ".design-value" : ".design-title"}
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
    <label>Title<input className="design-title" value={procedure.title}
      onChange={event => change({ title: event.target.value })} /></label>
    <div className="design-tools">
      <h3>Input parameters</h3>
      <button type="button" onClick={addRow}>Add Row</button>
      <button type="button" title="Restore the procedure from when this dialog opened"
        onClick={() => change(initial.procedure)}>Restore</button>
    </div>
    {procedure.inputs.length ? <div className="design-table">
      <table aria-label="Input parameters">
        <thead><tr><th>Name</th><th>Value</th><th>Min</th><th>Max</th><th aria-label="Actions" /></tr></thead>
        <tbody ref={rows}>{procedure.inputs.map((row, i) => <tr key={i}>
          {columns.map(field => <td key={field}>
            <input spellCheck={false} autoComplete="off" className={`design-${field}`}
              aria-label={`${field} ${i + 1}`} value={row[field]} onChange={event => editInput(i, field, event.target.value)} />
          </td>)}
          <td><button type="button" aria-label={`Delete Row ${i + 1}`}
            onClick={() => change({ inputs: procedure.inputs.filter((_, n) => n !== i) })}>Delete Row</button></td>
        </tr>)}</tbody>
      </table>
    </div> : <p>Add a row for each adjustable value. Min and Max can use component names.</p>}
    <div className="design-tools">
      <h3>Design procedure</h3>
      <button type="button" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>{expanded ? "Less" : "More"}</button>
    </div>
    {expanded && <>
      <textarea aria-label="Design procedure" spellCheck={false} rows={5} value={procedure.code}
        onChange={event => change({ code: event.target.value })} />
      <p>For a voltage divider, add a Vout input and use <code>R2:=R1*Vout/(V1-Vout)</code>.</p>
    </>}
    {preview && <section className="design-preview" aria-label="Preview">
      <h3>Proposed changes</h3>
      <div className="design-table">
        <table aria-label="Proposed changes">
          <thead><tr><th>Component</th><th>Current</th><th>Proposed</th></tr></thead>
          <tbody>{preview.changes.map(({ label, previous, value }) =>
            <tr key={label}><td>{label}</td><td>{previous}</td><td>{value}</td></tr>)}</tbody>
        </table>
      </div>
      {preview.code !== procedure.code && <details><summary>Updated annotations</summary><pre>{preview.code}</pre></details>}
    </section>}
    <p role="status">{applied ? "Applied to the schematic. Use Undo in the editor to reverse this run."
      : "Run updates the schematic immediately. Save & Close stores the procedure without running it."}</p>
  </Dialog>;
}
