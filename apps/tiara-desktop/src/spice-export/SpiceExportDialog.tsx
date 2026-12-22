import { useId, useRef, useState } from "react";
import * as bridge from "../bridge";
import { trapFocus, useModal } from "../shared/modal";
import type { SpiceExportInfo, SpiceExportOptions } from "./types";
import "./spice-export.css";

export function SpiceExportDialog({ initial, onClose }: { initial: SpiceExportInfo; onClose: () => void })
{
  const ref = useModal("select");
  const title = useId();
  const [options, setOptions] = useState(() => structuredClone(initial.options));
  const running = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const singleAnalysisTarget = options.target === "ltSpice" ? "LTspice" : options.target === "xyce" ? "Xyce" : undefined;
  async function run(action: () => Promise<void>)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError(""); setStatus("");
    try { await action(); }
    catch (reason) { setStatus(""); setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const close = () => run(async () => { await bridge.closeSpiceExport(initial.session); onClose(); });
  return <dialog ref={ref} className="workbench-dialog spice-export-dialog" aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <header><h2 id={title}>SPICE Export Options</h2><button type="button" disabled={busy} aria-label="Close SPICE Export Options" onClick={() => void close()}>×</button></header>
    <p className="spice-export-source">{initial.sourceName}</p>
    <form onSubmit={(event) =>
    {
      event.preventDefault();
      if (initial.blocked) { return; }
      void run(async () =>
      {
        setStatus("Choose an export file…");
        const path = await bridge.exportSpice(initial.session, options, (caption) => setStatus(caption ?? "Finishing export…"));
        setStatus(path ? `Exported netlist: ${path}` : "Export cancelled.");
      });
    }}>
      <fieldset disabled={busy} className="dialog-fields spice-export-fields">
        <label className="dialog-field">Target<select value={options.target} onChange={(event) => setOptions({ ...options, target: event.target.value as SpiceExportOptions["target"] })}>
          {initial.targets.map((choice) => <option key={choice.target} value={choice.target} disabled={!!choice.reason} title={choice.reason ?? undefined}>{choice.label}{choice.reason ? " (not available yet)" : ""}</option>)}
        </select></label>
        <fieldset className="spice-export-choices"><legend>SPICE macros exported by</legend>
          {(["reference", "content"] as const).map((mode) => <label key={mode}><input type="radio" name={`${title}-macros`} value={mode} checked={options.macroMode === mode} onChange={() => setOptions({ ...options, macroMode: mode })} />{mode === "reference" ? "Reference" : "Content"}</label>)}
        </fieldset>
        <fieldset className="spice-export-choices"><legend>Include analysis</legend>
          {([["transient", "Transient"], ["dcTransfer", "DC Transfer"], ["acTransfer", "AC Transfer"]] as const).map(([key, label]) => <label key={key}><input type="checkbox" checked={options[key]} onChange={(event) => setOptions({ ...options, [key]: event.target.checked })} />{label}</label>)}
        </fieldset>
      </fieldset>
      <p className="spice-export-help">Owned stock export supports resistors, inductors, capacitors, voltage sources and GND. Available formats: {initial.targets.filter((choice) => !choice.reason).map((choice) => choice.label).join(", ")}. Other components remain unavailable.</p>
      {singleAnalysisTarget && <p className="spice-export-help">For {singleAnalysisTarget}, select at most one analysis. Clear the other analysis selections before exporting.</p>}
      {options.target === "simplis" && <p className="spice-export-help">SIMPLIS supports stock circuit and transient export. DC sweeps are unavailable. AC requires a configured periodic operating point (POP) with a trigger gate. Clear DC and AC transfer before exporting.</p>}
      {(error || initial.blocked) && <p className="dialog-error spice-export-message" role="alert">{error || initial.blocked}</p>}
      {status && <p className="spice-export-message" role="status" aria-live="polite">{status}</p>}
      <footer><button type="submit" className="primary" disabled={busy || !!initial.blocked}>Export…</button><span className="toolbar-spacer" /><button type="button" disabled={busy} onClick={() => void close()}>Cancel</button></footer>
    </form>
  </dialog>;
}
