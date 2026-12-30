import { useEffect, useRef, useState } from "react";
import { checkFilterDesign, openWebsite } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Response } from "./Response";
import {
  bands, download, newFilter, readFilter, specification, type FilterDraft, type FilterPreview, type FilterSpec,
} from "./settings";
import "./filter-design.css";

interface Props
{
  draft: FilterDraft;
  onChange: (draft: FilterDraft) => void;
  busy: boolean;
  onCreate: (spec: FilterSpec) => Promise<void>;
  onClose: () => void;
}

export function FilterDesignDialog({ draft, onChange, busy, onCreate, onClose }: Props)
{
  const [checked, setChecked] = useState<{ spec: FilterSpec; preview: FilterPreview }>();
  const [pending, setPending] = useState<"check" | "load" | null>(null);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  useEffect(() => () => { request.current++; }, []);

  function change(edit: Partial<FilterDraft>)
  {
    request.current++;
    setPending(null);
    setError("");
    setChecked(undefined);
    onChange({ ...draft, ...edit });
  }

  async function check()
  {
    const id = ++request.current;
    setError("");
    setPending("check");
    setChecked(undefined);
    try
    {
      const spec = specification(draft);
      const preview = await checkFilterDesign(spec);
      if (request.current === id) { setChecked({ spec, preview }); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function build()
  {
    if (!checked || pending) { return; }
    setError("");
    try { await onCreate(checked.spec); }
    catch (reason) { setError(String(reason)); }
  }

  async function load(file: File)
  {
    const id = ++request.current;
    setPending("load");
    setError("");
    try
    {
      const settings = await readFilter(file);
      if (request.current === id) { change(settings); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  function save()
  {
    setError("");
    try
    {
      specification(draft);
      download("filter.json", JSON.stringify({ format: "tiara-filter-1", settings: draft }, null, 2), "application/json");
    }
    catch (reason) { setError(String(reason)); }
  }

  function field(key: "passDb" | "stopDb" | "resistance" | "capacitance" | "startHz" | "stopHz", label: string)
  {
    return <label>{label}<input value={draft[key]} autoComplete="off" spellCheck={false}
      onChange={event => change({ [key]: event.target.value })} /></label>;
  }

  const active = draft.realisation === "active";
  return <Dialog title="Filter Design" className="filter-design" busy={busy} initialFocus="select" error={error}
    helpAvailable onHelp={() => void openWebsite("filterDesign").catch(reason => setError(String(reason)))}
    onKeyDown={event => {
      if (event.key === "Enter" && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing)
      {
        event.preventDefault();
        if (!pending && !busy) { void check(); }
      }
    }}
    onCancel={onClose} onSubmit={() => void build()} submitLabel="Build" submitDisabled={!checked || !!pending}
    actions={<button type="button" disabled={busy || !!pending} onClick={() => void check()}>
      {pending === "check" ? "Checking…" : "Check"}
    </button>}>
    <section className="filter-inputs" aria-label="Filter settings" aria-busy={pending === "load"}>
      <div className="filter-tools">
        <input hidden ref={input} type="file" accept=".json,application/json" aria-label="Filter settings file"
          onChange={event => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) { void load(file); }
          }} />
        <button type="button" onClick={() => input.current?.click()}>Load settings</button>
        <button type="button" onClick={save}>Save settings</button>
        <button type="button" onClick={() => change(newFilter())}>Reset</button>
      </div>
      <label>Selectivity<select value={draft.selectivity} onChange={event => {
        const selectivity = event.target.value as FilterDraft["selectivity"];
        change({ selectivity, edges: bands[selectivity].edges });
      }}>
        {Object.entries(bands).map(([id, band]) => <option key={id} value={id}>{band.title}</option>)}
      </select></label>
      <label>Approximation<select value={draft.approximation}
        onChange={event => change({ approximation: event.target.value as FilterDraft["approximation"] })}>
        <option value="butterworth">Butterworth</option><option value="chebyshev">Chebyshev I</option>
        <option value="elliptic">Elliptic</option>
        {active && <option value="inversechebyshev">Inverse Chebyshev</option>}
      </select></label>
      {field("passDb", "Passband loss (dB)")}{field("stopDb", "Stopband loss (dB)")}
      <h3>Band edges</h3>
      {bands[draft.selectivity].labels.map((label, index) =>
        <label key={label}>{label} edge (Hz)<input spellCheck={false} autoComplete="off" value={draft.edges[index]}
          onChange={event => change({ edges: draft.edges.map((edge, i) => index === i ? event.target.value : edge) })} /></label>)}
      {field("startHz", "Sweep start (Hz)")}{field("stopHz", "Sweep stop (Hz)")}
      <h3>Implementation</h3>
      <label>Realisation<select value={draft.realisation}
        onChange={event => {
          const realisation = event.target.value as FilterDraft["realisation"];
          const reset = realisation === "passive" && draft.approximation === "inversechebyshev";
          change({ realisation, approximation: reset ? "butterworth" : draft.approximation });
        }}>
        <option value="passive">Passive LC</option><option value="active">Active Gm-C</option>
      </select></label>
      <label>First branch<select value={draft.seriesFirst ? "series" : "shunt"}
        onChange={event => change({ seriesFirst: event.target.value === "series" })}>
        <option value="series">Series</option><option value="shunt">Shunt</option>
      </select></label>
      {field("resistance", "Source resistance (Ω)")}
      {active && field("capacitance", "Gyrator capacitance (F)")}
      {active && <p>Ideal transconductance sources and capacitors replace the inductors.</p>}
      {(draft.approximation === "elliptic" || draft.approximation === "inversechebyshev") &&
        <p>Matched terminations use an odd prototype order up to 9. Band filters double that order.</p>}
    </section>
    {checked ? <Response {...checked} /> : <section className="filter-empty" role="status">
      <h3>{pending === "check" ? "Calculating response…" : "Filter preview"}</h3>
      <p>Choose Check to calculate gain, phase and component values. You can also download the SPICE netlist.</p>
      <p>Build opens an editable circuit in a new tab.</p>
      <p>Enter positive losses and increasing edge frequencies. Values accept SI prefixes, such as 10k or 10 kHz.</p>
    </section>}
  </Dialog>;
}
