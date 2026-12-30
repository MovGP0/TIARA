import { useId, useRef } from "react";
import { SourceEditor } from "../shared/SourceCode";
import type { SpiceAmplifier } from "./settings";

type Model = SpiceAmplifier<string>;

interface Props
{
  model: Model;
  onChange: (model: Model) => void;
  onImport: (file: File) => void;
}

// Completion hints only. Rust resolves the complete .SUBCKT and verifies the mapping.
function declarations(source: string)
{
  const result = new Map<string, string[]>();
  const lines = source.replace(/\r?\n[ \t]*\+/g, " ").split(/\r?\n/);
  for (const line of lines)
  {
    const [directive, name, ...tokens] = line.split(/[;$]/, 1)[0].trim().split(/[\s,()]+/);
    if (directive.toLowerCase() !== ".subckt" || !name) { continue; }
    const end = tokens.findIndex(token => /^(?:params|optional):|=/i.test(token));
    result.set(name, end < 0 ? tokens : tokens.slice(0, end));
  }
  return result;
}

export function SpiceModel({ model, onChange, onImport }: Props)
{
  const input = useRef<HTMLInputElement>(null);
  const names = useId();
  const pins = useId();
  const headers = declarations(model.source);
  const rails = model.supply !== undefined;
  const change = (patch: Partial<Model>) => onChange({ ...model, ...patch });
  function pin(key: "positive" | "negative" | "output" | "positiveRail" | "negativeRail", label: string)
  {
    return <label>{label}<input list={pins} spellCheck={false} value={model[key] ?? ""}
      onChange={event => change({ [key]: event.target.value })} /></label>;
  }
  return <section className="filter-spice filter-inputs" aria-label="Op-amp mapping">
    <div className="filter-tools">
      <strong>SPICE op-amp</strong>
      <input hidden ref={input} type="file" accept=".lib,.cir,.sp,.spi,.spice,.sub,.txt" aria-label="SPICE model file"
        onChange={event => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) { onImport(file); }
        }} />
      <button type="button" onClick={() => input.current?.click()}>Import SPICE…</button>
    </div>
    <p>Paste a self-contained .SUBCKT or import up to 64 KiB of UTF-8 text. Settings and generated circuits include the source.</p>
    <SourceEditor aria-label="SPICE source" language="spice" value={model.source}
      placeholder=".SUBCKT AMP IN+ IN- OUT" onChange={event => change({ source: event.target.value })} />
    <datalist id={names}>{Array.from(headers.keys(), name => <option key={name} value={name} />)}</datalist>
    <datalist id={pins}>{headers.get(model.model)?.map((name, i) => <option key={i} value={name} />)}</datalist>
    <label>Subcircuit name<input list={names} spellCheck={false} value={model.model}
      onChange={event => change({ model: event.target.value })} /></label>
    <label>Terminals<select value={rails ? "5" : "3"}
      onChange={event => change(event.target.value === "5"
        ? { positiveRail: "", negativeRail: "", supply: "15" }
        : { positiveRail: undefined, negativeRail: undefined, supply: undefined })}>
      <option value="3">3 pins</option><option value="5">5 pins with supply</option>
    </select></label>
    <p>Assign a distinct terminal name or number from the declaration to each role.</p>
    {pin("positive", "Non-inverting (+)")}{pin("negative", "Inverting (−)")}
    {pin("output", "Output")}
    {rails && <>
      <label>Supply (±V)<input value={model.supply} onChange={event => change({ supply: event.target.value })} /></label>
      {pin("positiveRail", "Positive rail")}{pin("negativeRail", "Negative rail")}
    </>}
  </section>;
}
