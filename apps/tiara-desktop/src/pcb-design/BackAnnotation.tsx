import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { DesignProps, Layout } from "./types";
import "./annotation.css";

export function BackAnnotation({ layout, name, busy, error, send, onClose }:
  Pick<DesignProps, "busy" | "error" | "send"> & { layout: Layout; name: string; onClose: () => void })
{
  const [values, setValues] = useState(new Map<string, string>());
  const [filter, setFilter] = useState("");
  const [complete, setComplete] = useState("");
  const [submitted, setSubmitted] = useState(false);
  const changes = [...values].filter(([old, next]) => old !== next);
  const occupied = new Set(layout.parts.map(p => p.reference.toLowerCase()));
  const targets = changes.map(([, next]) => next.toLowerCase());
  const invalid = changes.find(([, next]) => !/^[a-z][a-z0-9_-]{0,127}$/i.test(next) || /^(circuit|components)$/i.test(next));
  const collision = targets.find(ref => occupied.has(ref));
  const problem = invalid ? "Use a letter first, then letters, numbers, underscores or hyphens. Circuit and Components are reserved."
    : collision ? "A reference is already in use. Choose an unused name for each part."
    : new Set(targets).size !== targets.length ? "Two parts have the same new reference." : "";
  const needle = filter.trim().toLowerCase();
  const shown = layout.parts.filter(p => [p.reference, p.value, p.footprint, values.get(p.reference) ?? ""]
    .some(field => field.toLowerCase().includes(needle)));
  async function save()
  {
    setSubmitted(true);
    const result = await send({ kind: "backAnnotate", changes: Object.fromEntries(changes) });
    if (result?.message) { setComplete(result.message); }
  }
  if (complete)
  {
    return <Dialog title="Reference changes exported" className="pcb-sync" busy={false} error="" showHelp={false}
      helpAvailable={false} onSubmit={() => setComplete("")} onCancel={onClose} submitLabel="Review" cancelLabel="Done">
      <p role="status">{complete}</p>
      <p>The current board is unchanged. After importing the references, open the new .tiara-pcb file from the updated schematic.</p>
    </Dialog>;
  }
  return <Dialog title="Back-annotate references" className="pcb-sync" busy={busy} error={problem || (submitted ? error : "")}
    onCancel={onClose} onSubmit={() => void save()} showHelp={false} helpAvailable={false}
    submitLabel="Export pair…" submitDisabled={!!problem || !changes.length}>
    <strong>{name}</strong>
    <p>Rename parts in a new board copy. Choose an unused .ban filename to create both the reference changes and a matching .tiara-pcb file beside it. Import the .ban before making further schematic edits.</p>
    <input type="search" aria-label="Find component" placeholder="Find reference, value or footprint" value={filter}
      onChange={event => setFilter(event.target.value)} onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />
    <div className="pcb-rename-list">
      {shown.map(p => <label key={p.reference}>
        <b>{p.reference}</b><span>{p.value}<small>{p.footprint}</small></span>
        <input aria-label={"New reference for " + p.reference} value={values.get(p.reference) ?? p.reference} maxLength={128}
          onChange={event => { setSubmitted(false); setValues(new Map(values).set(p.reference, event.target.value)); }} />
      </label>)}
      {!shown.length && <p>No matching components.</p>}
    </div>
    <section>
      <h3>Changes<span>{changes.length}</span></h3>
      <ul>{changes.map(([old, next]) => <li key={old}>{old} → {next}
        <button type="button" aria-label={"Reset " + old} onClick={() =>
        {
          const remaining = new Map(values);
          remaining.delete(old);
          setValues(remaining);
          setSubmitted(false);
        }}>Reset</button></li>)}</ul>
    </section>
  </Dialog>;
}
