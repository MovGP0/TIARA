import { useEffect, useMemo, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { SourceCode, SourceEditor } from "../shared/SourceCode";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import { hdlNames, type MacroPropertiesDraft, type MacroPropertiesSpec } from "./types";
import "./macro-wizard.css";

interface Props {
  draft: MacroPropertiesDraft;
  onPreview: (spec: MacroPropertiesSpec) => Promise<ModelPreview>;
  onApply: (spec: MacroPropertiesSpec) => Promise<void>;
  onCancel: () => void;
}

const storageNames = {
  linked: "Linked SPICE file", embedded: "Embedded SPICE model", unresolved: "Unresolved source",
  schematic: "Embedded schematic", block: "Schematic block", vhdl: "Embedded VHDL", verilog: "Embedded Verilog",
};

interface Preview {
  spec: MacroPropertiesSpec;
  data?: ModelPreview;
  error?: string;
}

export function MacroProperties({ draft, onPreview, onApply, onCancel }: Props)
{
  const hdl = draft.storage === "vhdl" || draft.storage === "verilog" ? draft.storage : undefined;
  const [fields, setFields] = useState<MacroPropertiesSpec>({
    token: draft.token, name: draft.name, label: draft.label, parameters: draft.parameters, device: null, embed: false,
    ...(hdl ? { [hdl]: draft[hdl] } : {}),
  });
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const spec = useMemo(() => ({ ...fields, name: fields.name.trim(), label: fields.label.trim() || "U" }), [fields]);
  const [preview, setPreview] = useState<Preview | null>({ spec, data: draft.preview });
  const current = preview?.spec === spec ? preview : undefined;
  const nameError = !spec.name ? "Enter a macro name." : "";
  const prefixError = !/^[a-zA-Z]{1,128}$/.test(spec.label) ? "Use up to 128 letters A–Z for the default prefix." : "";
  const sourceError = hdl && !fields[hdl]?.trim() ? `Enter the ${hdlNames[hdl]} source.` : "";
  const valid = !nameError && !prefixError && !sourceError;
  const spice = draft.storage === "linked" || draft.storage === "embedded";
  const editableParameters = spice && !!draft.defaults.trim();
  const sourceLabel = useRef<HTMLLabelElement>(null);
  const location = hdl && /(?:VHDL|Verilog) line (\d+), column (\d+):/.exec(error || current?.error || "");

  function showDiagnostic()
  {
    const field = sourceLabel.current?.querySelector("textarea");
    if (!field || !location) return;
    const line = Number(location[1]) - 1;
    const column = Number(location[2]) - 1;
    // Textareas normalize CRLF and use UTF-16 offsets. The compiler counts Unicode characters.
    const lines = field.value.split("\n");
    const text = Array.from(lines[line] ?? "");
    const start = lines.slice(0, line).reduce((offset, row) => offset + row.length + 1, 0)
      + text.slice(0, column).join("").length;
    field.focus();
    field.setSelectionRange(start, start + (text[column]?.length ?? 0));
    field.scrollTop = line * parseFloat(getComputedStyle(field).lineHeight) - field.clientHeight / 2;
  }

  function edit(changes: Partial<MacroPropertiesSpec>)
  {
    setError("");
    setFields(previous => ({ ...previous, ...changes }));
  }

  // Only a preview of these exact fields can enable Apply. Ignore replies after edits or cancellation.
  useEffect(() =>
  {
    if (!valid || current) { return; }
    let active = true;
    const timer = setTimeout(() =>
    {
      onPreview(spec).then(
        data => { if (active) { setPreview({ spec, data }); } },
        reason => { if (active) { setPreview({ spec, error: String(reason) }); } },
      );
    }, 150);
    return () => { active = false; clearTimeout(timer); };
  }, [valid, current, onPreview, spec]);

  async function apply()
  {
    if (busy || !valid || !current?.data) { return; }
    setBusy(true); setError("");
    try { await onApply(spec); }
    catch (reason) { setBusy(false); setError(String(reason)); }
  }

  return <Dialog title="Edit Macro Properties" className="macro-wizard macro-properties" initialFocus='input[aria-label="Macro name"]'
    busy={busy} error={error || nameError || prefixError || sourceError || current?.error || ""} helpAvailable={false} showHelp={false}
    submitDisabled={!valid || !current?.data} submitLabel="Apply" onSubmit={() => void apply()} onCancel={onCancel}
    actions={current?.error && <button type="button" onClick={() => setPreview(null)}>Retry preview</button>}>
    <div className="macro-wizard-split">
      <div className="macro-wizard-page">
        <h3 className="macro-wizard-title">{draft.preview.part.label} · {storageNames[draft.storage]}</h3>
        {!hdl && draft.source && <p className="macro-wizard-hint">{draft.source}</p>}
        {draft.storage === "linked" && <label className="macro-wizard-check">
          <input type="checkbox" checked={fields.embed} onChange={event => edit({ embed: event.target.checked })} />
          Embed a copy and remove the file link
        </label>}
        <label className="dialog-field">Macro name
          <input aria-label="Macro name" value={fields.name} spellCheck={false} aria-invalid={!!nameError}
            onChange={event => edit({ name: event.target.value })} />
        </label>
        <label className="dialog-field">Default prefix
          <input value={fields.label} placeholder="U" spellCheck={false} aria-invalid={!!prefixError}
            onChange={event => edit({ label: event.target.value })} />
        </label>
        <p className="macro-wizard-hint">The prefix applies to future placements. This instance keeps {draft.preview.part.label}.</p>
        <label className="dialog-field">Symbol
          <select aria-label="Symbol" disabled={!draft.shapes.length}
            value={draft.shapes.findIndex(shape => shape.device === fields.device && (shape.library ?? null) === (fields.library ?? null))}
            onChange={event => {
              const shape = draft.shapes[Number(event.target.value)];
              edit({ device: shape?.device ?? null, library: shape?.library ?? undefined });
            }}>
            <option value={-1}>{draft.shape} (current)</option>
            {draft.shapes.map((shape, index) => <option key={index} value={index}>{shape.library && `${shape.library} / `}{shape.device || "Automatic"}</option>)}
          </select>
        </label>
        {hdl && <>
          <label ref={sourceLabel} className="macro-wizard-stack">{hdlNames[hdl]} source
            <SourceEditor language={hdl} rows={12} value={fields[hdl] ?? ""}
              aria-invalid={!!sourceError || !!current?.error} onChange={event => edit({ [hdl]: event.target.value })} />
          </label>
          {location && <button type="button" onClick={showDiagnostic}>Go to line {location[1]}, column {location[2]}</button>}
          <p className="macro-wizard-hint">Keep the {hdl === "vhdl" ? "entity" : "module"} name, port names, directions, vector ranges and order.
            {hdl === "verilog" && " Verilog names are case-sensitive."} Apply updates only this instance.
            Run Digital Timing Analysis to see the new waveforms.</p>
        </>}
        {!hdl && (spice || draft.defaults || draft.parameters) && <>
          <label className="macro-wizard-stack">SPICE defaults
            <SourceEditor language="spice" rows={2} value={draft.defaults} readOnly placeholder="No default parameters" />
          </label>
          <label className="macro-wizard-stack">Parameter overrides
            <SourceEditor language="spice" rows={2} value={fields.parameters} readOnly={!editableParameters}
              onChange={event => edit({ parameters: event.target.value })} />
          </label>
          {editableParameters && <p className="macro-wizard-hint">Enter assignments such as GAIN=2 for this instance. Clear them to use the source defaults.</p>}
        </>}
        {draft.spice && <details className="macro-wizard-excerpt">
          <summary>SPICE source</summary>
          <SourceCode language="spice" aria-label="SPICE source" tabIndex={0}>{draft.spice}</SourceCode>
        </details>}
      </div>
      <aside className="macro-wizard-preview" aria-label="Macro symbol preview" aria-busy={valid && !current}>
        {current?.data ? <div className="model-symbol-preview">
          <SymbolPreview part={current.data.part} symbol={current.data.symbol} native={false} />
        </div> : <div className="macro-wizard-placeholder" />}
        <p className="macro-wizard-hint" role="status">{!valid || current?.error ? "Preview unavailable"
          : current?.data ? `${current.data.part.label} · ${spec.name} · ${current.data.part.pins.length} pins`
          : hdl ? `Checking ${hdlNames[hdl]}…` : "Updating preview…"}</p>
      </aside>
    </div>
  </Dialog>;
}
