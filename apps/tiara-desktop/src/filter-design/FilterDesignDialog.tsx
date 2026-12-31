import { useEffect, useRef, useState } from "react";
import { checkFilterDesign, exportFilterDtb, exportFilterMacro, openWebsite } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { readDtb, StoredDtb } from "./Dtb";
import { Response } from "./Response";
import { SpiceModel } from "./SpiceModel";
import {
  bands, checkSourceSize, download, newFilter, newSpice, readFilter, readSpice, settingsText, specification,
  type FilterDraft, type FilterPreview, type FilterSpec, type SpiceAmplifier,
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
  const [pending, setPending] = useState<"check" | "load" | "macro" | "dtb" | null>(null);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const custom = useRef<SpiceAmplifier<string> | undefined>(undefined);
  useEffect(() => () => { request.current++; }, []);

  function apply(settings: FilterDraft)
  {
    request.current++;
    setPending(null);
    setError("");
    setChecked(undefined);
    onChange(settings);
  }

  function change(edit: Partial<FilterDraft>)
  {
    apply({ ...draft, ...edit });
  }

  function replace(settings: FilterDraft)
  {
    custom.current = undefined;
    apply(settings);
  }

  function editSpice(amplifier: SpiceAmplifier<string>)
  {
    // Reject oversized pastes before the syntax highlighter sees them.
    try { checkSourceSize(amplifier.source); }
    catch (reason) { setError(String(reason)); return; }
    change({ amplifier });
  }

  function chooseAmplifier(amplifier: FilterDraft["amplifier"], realisation: FilterDraft["realisation"] = "active")
  {
    if (draft.amplifier?.type === "spice") { custom.current = draft.amplifier; }
    const reset = realisation === "passive" && draft.approximation === "inversechebyshev";
    change({ realisation, amplifier, approximation: reset ? "butterworth" : draft.approximation });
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

  async function load(file: File, spice = false)
  {
    const id = ++request.current;
    setPending("load");
    setError("");
    try
    {
      const settings = spice ? { ...draft, amplifier: await readSpice(file) }
        : /\.dtb$/i.test(file.name) ? await readDtb(file) : await readFilter(file);
      if (request.current === id) { replace(settings); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function exportMacro()
  {
    if (!checked || pending) { return; }
    const id = ++request.current;
    setPending("macro");
    setError("");
    try
    {
      const text = await exportFilterMacro(checked.spec);
      if (request.current === id) { download("filter.tsm", text, "application/json"); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  async function saveDtb()
  {
    const id = ++request.current;
    setPending("dtb");
    setError("");
    try
    {
      const bytes = await exportFilterDtb(specification(draft), draft.dtb?.original ?? null);
      if (request.current === id) { download("filter.dtb", new Uint8Array(bytes), "application/octet-stream"); }
    }
    catch (reason) { if (request.current === id) { setError(String(reason)); } }
    finally { if (request.current === id) { setPending(null); } }
  }

  function save()
  {
    setError("");
    try
    {
      download("filter.json", settingsText(draft), "application/json");
    }
    catch (reason) { setError(String(reason)); }
  }

  function field(key: "passDb" | "stopDb" | "passDb2" | "stopDb2" | "resistance" | "capacitance" | "startHz" | "stopHz",
    label: string, placeholder?: string)
  {
    return <label>{label}<input value={draft[key] ?? ""} placeholder={placeholder} autoComplete="off" spellCheck={false}
      onChange={event => change({ [key]: event.target.value })} /></label>;
  }

  const active = draft.realisation === "active";
  const bandstop = draft.selectivity === "bandstop";
  const band = bandstop || draft.selectivity === "bandpass";
  const { amplifier } = draft;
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
      <div className="filter-tools filter-files">
        <input hidden ref={input} type="file" accept=".json,.dtb,application/json" aria-label="Filter settings file"
          onChange={event => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) { void load(file); }
          }} />
        <button type="button" title="Open TIARA JSON or a legacy DTB file" onClick={() => input.current?.click()}>Load settings</button>
        <button type="button" title="Download TIARA JSON" onClick={save}>Save settings</button>
        <button type="button" className="filter-save-dtb" onClick={() => void saveDtb()} disabled={!!pending}>
          {pending === "dtb" ? "Saving…" : "Save DTB"}
        </button>
        <button type="button" onClick={() => replace(newFilter())}>Reset</button>
      </div>
      <p>Load JSON or DTB. Use Save settings for JSON with circuit options, or Save DTB for filter limits and coefficients.</p>
      <label>Selectivity<select value={draft.selectivity} onChange={event => {
        const selectivity = event.target.value as FilterDraft["selectivity"];
        change({ selectivity, edges: bands[selectivity].edges, passDb2: undefined, stopDb2: undefined });
      }}>
        {Object.entries(bands).map(([id, band]) => <option key={id} value={id}>{band.title}</option>)}
      </select></label>
      <label>Approximation<select value={draft.approximation}
        onChange={event => change({ approximation: event.target.value as FilterDraft["approximation"] })}>
        <option value="butterworth">Butterworth</option><option value="chebyshev">Chebyshev I</option>
        <option value="elliptic">Elliptic</option>
        {active && <option value="inversechebyshev">Inverse Chebyshev</option>}
      </select></label>
      {field("passDb", bandstop ? "Passband 1 loss (dB)" : "Passband loss (dB)")}
      {field("stopDb", band ? "Stopband 1 loss (dB)" : "Stopband loss (dB)")}
      {bandstop && field("passDb2", "Passband 2 loss (dB)", draft.passDb)}
      {band && field("stopDb2", "Stopband 2 loss (dB)", draft.stopDb)}
      {band && <p>Leave the second limit blank to match the first. Synthesis uses the stricter limit of each pair.</p>}
      <h3>Band edges</h3>
      {bands[draft.selectivity].labels.map((label, index) =>
        <label key={label}>{label} edge (Hz)<input spellCheck={false} autoComplete="off" value={draft.edges[index]}
          onChange={event => change({ edges: draft.edges.map((edge, i) => index === i ? event.target.value : edge) })} /></label>)}
      {field("startHz", "Sweep start (Hz)")}{field("stopHz", "Sweep stop (Hz)")}
      <h3>Implementation</h3>
      <label>Realisation<select value={amplifier ? "opamp" : draft.realisation}
        onChange={event => {
          const mode = event.target.value;
          if (mode === "opamp") { chooseAmplifier({ type: "ideal" }); }
          else if (mode === "passive" || mode === "active") { chooseAmplifier(undefined, mode); }
        }}>
        <option value="passive">Passive LC</option><option value="active">Active Gm-C</option>
        <option value="opamp">Active op-amp</option>
      </select></label>
      <label>First branch<select value={draft.seriesFirst ? "series" : "shunt"}
        onChange={event => change({ seriesFirst: event.target.value === "series" })}>
        <option value="series">Series</option><option value="shunt">Shunt</option>
      </select></label>
      {field("resistance", "Source resistance (Ω)")}
      {active && field("capacitance", amplifier ? "Integrator capacitance (F)" : "Gyrator capacitance (F)")}
      {active && !amplifier && <p>Ideal transconductance sources and capacitors replace the inductors.</p>}
      {amplifier && <>
        <label className="filter-model">Op-amp model<select value={amplifier.type} onChange={event => {
          const type = event.target.value;
          if (type === "spice") { chooseAmplifier(custom.current ?? newSpice()); }
          else if (type === "ideal" || type === "standard") { chooseAmplifier({ type }); }
        }}>
          <option value="ideal">Ideal</option><option value="standard">Standard</option>
          <option value="spice">Custom SPICE</option>
        </select></label>
        <p>Four op-amps simulate each inductor.
          {amplifier.type === "ideal" && " Ideal amplifiers have unlimited gain and bandwidth."}
          {amplifier.type === "standard" && " The single-pole model has a DC gain of 100,000 and a 10 MHz gain-bandwidth product."}
        </p>
        {amplifier.type === "spice" && checked && <div className="filter-tools">
          <strong>{amplifier.model}</strong>
          <button type="button" onClick={() => change({})}>Edit model</button>
        </div>}
      </>}
      {(draft.approximation === "elliptic" || draft.approximation === "inversechebyshev") &&
        <p>Matched terminations use an odd prototype order up to 9. Band filters double that order.</p>}
    </section>
    {checked ? <Response {...checked} onExport={() => void exportMacro()} exporting={pending === "macro"} disabled={!!pending} />
      : amplifier?.type === "spice" ? <SpiceModel model={amplifier} onChange={editSpice}
        onImport={file => void load(file, true)} />
      : draft.dtb ? <StoredDtb filter={draft.dtb.filter} /> : <section className="filter-empty" role="status">
      <h3>{pending === "check" ? "Calculating response…" : "Filter preview"}</h3>
      <p>Choose Check to calculate gain, phase and component values. You can also download the SPICE netlist.</p>
      <p>Build opens an editable circuit. Download a .tsm macro to reuse the filter in another schematic.</p>
      <p>Enter positive losses and increasing edge frequencies. Values accept SI prefixes, such as 10k or 10 kHz.</p>
    </section>}
  </Dialog>;
}
