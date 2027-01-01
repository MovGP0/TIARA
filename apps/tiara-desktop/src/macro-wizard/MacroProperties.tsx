import { useEffect, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { SourceCode, SourceEditor } from "../shared/SourceCode";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import type { MacroPropertiesDraft, MacroPropertiesSpec } from "./types";
import "./macro-wizard.css";

interface Props {
  draft: MacroPropertiesDraft;
  onPreview: (spec: MacroPropertiesSpec) => Promise<ModelPreview>;
  onApply: (spec: MacroPropertiesSpec) => Promise<void>;
  onCancel: () => void;
}

type FieldsCommand = {
  kind: "fields"; spec: MacroPropertiesSpec; initial: boolean; revision: number;
  error: string; invalidSource: boolean; editable: boolean;
};
type PropertiesCommand = FieldsCommand | { kind: "diagnostic"; line: number; column: number };

export function MacroProperties(props: Props)
{
  return <PropertiesSession key={props.draft.token} {...props} />;
}

function PropertiesSession({ draft, onPreview, onApply, onCancel }: Props)
{
  const { storage, preview: initial, spice, shapes, vhdl, verilog, ...metadata } = draft;
  const hdl = storage === "vhdl" || storage === "verilog" ? storage : undefined;
  const [source, setSource] = useState({ value: hdl ? (hdl === "vhdl" ? vhdl : verilog) ?? "" : draft.parameters, revision: 0 });
  const [fields, setFields] = useState<FieldsCommand>();
  const [preview, setPreview] = useState<ModelPreview | null>(initial);
  const [failure, setFailure] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);

  function send(command: PropertiesCommand)
  {
    if (command.kind === "fields") {
      if (command.revision !== source.revision) return;
      setFields(command);
      setError("");
      setFailure("");
      if (!command.initial) setPreview(null);
      return;
    }
    const field = input.current;
    if (!field) return;
    // The compiler counts Unicode characters, while the browser selects UTF-16 offsets.
    const line = command.line - 1, column = command.column - 1;
    const lines = field.value.split("\n");
    const text = Array.from(lines[line] ?? "");
    const start = lines.slice(0, line).reduce((offset, row) => offset + row.length + 1, 0)
      + text.slice(0, column).join("").length;
    field.focus();
    field.setSelectionRange(start, start + (text[column]?.length ?? 0));
    field.scrollTop = line * parseFloat(getComputedStyle(field).lineHeight) - field.clientHeight / 2;
  }

  function edit(value: string)
  {
    setSource(previous => ({ value, revision: previous.revision + 1 }));
    setPreview(null);
    setFailure("");
    setError("");
  }

  useEffect(() => {
    if (preview || failure || !fields || fields.initial || fields.error || fields.revision !== source.revision) return;
    let active = true;
    const timer = setTimeout(() => {
      onPreview(fields.spec).then(
        data => { if (active) setPreview(data); },
        reason => { if (active) setFailure(String(reason)); },
      );
    }, 150);
    return () => { active = false; clearTimeout(timer); };
  }, [fields, source.revision, onPreview, preview, failure]);

  const ready = !!fields && fields.revision === source.revision && !fields.error && !!preview;
  async function apply()
  {
    if (busy || !ready || !fields) return;
    setBusy(true);
    setError("");
    try { await onApply(fields.spec); }
    catch (reason) { setBusy(false); setError(String(reason)); }
  }

  return <Dialog title="Edit Macro Properties" className="macro-wizard macro-properties" initialFocus='input[aria-label="Macro name"]'
    busy={busy} error={error || fields?.error || failure} helpAvailable={false} showHelp={false}
    submitDisabled={!ready} submitLabel="Apply" onSubmit={() => void apply()} onCancel={onCancel}
    actions={failure && <button type="button" onClick={() => edit(source.value)}>Retry preview</button>}>
    <Rsx<PropertiesCommand> view="MacroProperties" send={send}
      snapshot={{ ...metadata, storage, original: initial.part.label, ...source, hasSpice: !!spice,
        shapes: shapes.map(({ device, library }) => ({ device, library })), failure, error,
        preview: preview && { label: preview.part.label, pins: preview.part.pins.length } }}
      slots={{
        hdl: hdl && <SourceEditor ref={input} language={hdl} rows={12} value={source.value}
          aria-invalid={!!fields?.invalidSource || !!failure} onChange={event => edit(event.target.value)} />,
        defaults: <SourceEditor language="spice" rows={2} value={draft.defaults} readOnly placeholder="No default parameters" />,
        parameters: <SourceEditor language="spice" rows={2} value={source.value} readOnly={!fields?.editable}
          onChange={event => edit(event.target.value)} />,
        spice: spice && <SourceCode language="spice" aria-label="SPICE source" tabIndex={0}>{spice}</SourceCode>,
        preview: preview && <SymbolPreview part={preview.part} symbol={preview.symbol} native={false} />,
      }} />
  </Dialog>;
}
