import { useState } from "react";
import type { AcDiagram, AcTransferSettings, TransientSettings } from "../analysis";
import { Dialog } from "../shared/Dialog";
import "./frequency.css";

type Mode = "s" | "y" | "z" | "h" | "impedance" | "transmission" | "reflection";
type Startup = TransientSettings["startingPoint"];
export type FrequencySettings = { sweep: AcTransferSettings } & (
  { kind: "network"; analyzer: string; mode: Mode; entry: number; reference: string; smith?: boolean } |
  { kind: "multisine"; source: string; amplitude: string; cycles: number; settling: string; startingPoint: Startup; impulseWidth: string | null }
);
const modes: Record<Mode, string> = { s: "S", z: "Z", y: "Y", h: "H", impedance: "Impedance", transmission: "Transmission", reflection: "Reflection" };
const diagrams: Record<AcDiagram, string> = { amplitude: "Amplitude", phase: "Phase", bode: "Bode", groupDelay: "Group delay", nyquist: "Nyquist" };
const pairs = (mode: Mode) => mode === "transmission" ? [2, 1] : mode === "impedance" || mode === "reflection" ? [0, 3] : [0, 2, 1, 3];

export function FrequencyDialog({ kind, initial, sources, analyzers, busy, onCancel, onSubmit }: {
  kind: FrequencySettings["kind"]; initial?: FrequencySettings; sources: string[]; analyzers: string[]; busy: boolean;
  onCancel: () => void; onSubmit: (settings: FrequencySettings) => Promise<string | null>;
})
{
  const network = kind === "network";
  const choices = network ? analyzers : sources.filter(name => /^v/i.test(name));
  const previous = initial?.kind === "network" ? initial : undefined;
  const signal = initial?.kind === "multisine" ? initial : undefined;
  const [sweep, setSweep] = useState<AcTransferSettings>(initial?.sweep ?? {
    startFrequency: "1k", endFrequency: network ? "1meg" : "8k", points: network ? "201" : "8",
    sweepType: network ? "logarithmic" : "linear", diagrams: ["bode"], loopGainOnly: false,
  });
  const selected = previous?.analyzer ?? signal?.source ?? "";
  const [source, setSource] = useState(choices.includes(selected) ? selected : choices[0] ?? "");
  const [mode, setMode] = useState<Mode>(previous?.mode ?? "s");
  const [smith, setSmith] = useState(previous?.smith ?? false);
  const [entry, setEntry] = useState(previous?.entry ?? 2);
  const [reference, setReference] = useState(previous?.reference ?? "50");
  const [amplitude, setAmplitude] = useState(signal?.amplitude ?? "10m");
  const [cycles, setCycles] = useState(String(signal?.cycles ?? 2));
  const [settling, setSettling] = useState(signal?.settling ?? "1m");
  const [startup, setStartup] = useState<Startup>(signal?.startingPoint ?? "calculateOperatingPoint");
  const [impulse, setImpulse] = useState(signal?.impulseWidth != null);
  const [width, setWidth] = useState(signal?.impulseWidth ?? "10u");
  const [error, setError] = useState("");
  function accept()
  {
    if (!source) { setError(network ? "Place a Network analyzer and connect both port pairs." : "Place a voltage source."); return; }
    if (!smith && !sweep.diagrams.length) { setError("Choose at least one diagram."); return; }
    if (!network && (!Number.isInteger(Number(cycles)) || Number(cycles) < 1 || Number(cycles) > 128))
    { setError("Choose 1 to 128 complete cycles."); return; }
    void onSubmit(network ? { kind, sweep, analyzer: source, mode, entry, reference, ...(smith && { smith }) } :
      { kind, sweep, source, amplitude, cycles: Number(cycles), settling, startingPoint: startup, impulseWidth: impulse ? width : null })
      .then(why => setError(why ?? ""));
  }
  return <Dialog title={network ? "Network Analysis" : "AC Multisine Analysis"} className="frequency-dialog"
    busy={busy} initialFocus="select" error={error} showHelp={false} helpAvailable={false} onSubmit={accept} onCancel={onCancel}>
    <div className="frequency-grid">
      <label className="dialog-field">{network ? "Analyzer" : "Voltage source"}
        <select value={source} onChange={e => setSource(e.target.value)}>
          {!choices.length && <option value="">None placed</option>}
          {choices.map(name => <option key={name}>{name}</option>)}
        </select>
      </label>
      <label className="dialog-field">Sweep
        <select value={sweep.sweepType} onChange={e => setSweep({ ...sweep, sweepType: e.target.value as AcTransferSettings["sweepType"] })}>
          <option value="linear">Linear</option><option value="logarithmic">Logarithmic</option>
        </select>
      </label>
      {(["startFrequency", "endFrequency", "points"] as const).map((field, i) =>
        <label key={field} className="dialog-field">{["Start (Hz)", "End (Hz)", "Points"][i]}
          <input value={sweep[field]} onChange={e => setSweep({ ...sweep, [field]: e.target.value })} />
        </label>)}
      {network ? <>
        <label className="dialog-field">Reference (Ω)<input value={reference} onChange={e => setReference(e.target.value)} /></label>
        <label className="dialog-field">Mode<select value={mode} onChange={e =>
        {
          const next = e.target.value as Mode; setMode(next);
          if (next !== "s") { setSmith(false); }
          if (!pairs(next).includes(entry)) { setEntry(pairs(next)[0]); }
        }}>{Object.entries(modes).map(([key, name]) => <option key={key} value={key}>{name}</option>)}</select></label>
        <label className="dialog-field">Port pair<select disabled={smith} value={entry} onChange={e => setEntry(Number(e.target.value))}>
          {pairs(mode).map(index => <option key={index} value={index}>{modes[mode]}{["11", "12", "21", "22"][index]}</option>)}
        </select></label>
      </> : <>
        <label className="dialog-field">Cycles<input value={cycles} onChange={e => setCycles(e.target.value)} /></label>
        <label className="dialog-field">Amplitude (V)<input value={amplitude} onChange={e => setAmplitude(e.target.value)} /></label>
        <label className="dialog-field">Steady-state (s)<input value={settling} onChange={e => setSettling(e.target.value)} /></label>
        <label className="dialog-field">Input signal<select value={impulse ? "impulse" : "multisine"} onChange={e => setImpulse(e.target.value === "impulse")}>
          <option value="multisine">Multisine</option><option value="impulse">Impulse</option></select></label>
        <label className="dialog-field">Impulse width (s)<input disabled={!impulse} value={width} onChange={e => setWidth(e.target.value)} /></label>
        <label className="dialog-field startup">Initial state<select value={startup} onChange={e => setStartup(e.target.value as Startup)}>
          <option value="calculateOperatingPoint">Calculate operating point</option><option value="useInitialConditions">Use initial conditions</option>
          <option value="zeroInitialValues">Zero initial values</option></select></label>
      </>}
    </div>
    {network && mode === "s" && <label><input type="checkbox" checked={smith}
      onChange={e => setSmith(e.target.checked)} />Smith chart only</label>}
    <p>{smith ? "Plot S11 and S22 together. Use the cursors to inspect all four S parameters at each frequency." :
      network ? "Connect P1 and P2 across a passive circuit. The first index is the receiving port." :
      "Place an output marker. Choose 2–64 tones that each complete whole periods during the selected cycles of the lowest tone."}</p>
    {!smith && <div className="frequency-plots">{(Object.keys(diagrams) as AcDiagram[]).map(d =>
      <label key={d}><input type="checkbox" checked={sweep.diagrams.includes(d)} onChange={e =>
        setSweep({ ...sweep, diagrams: e.target.checked ? [...sweep.diagrams, d] : sweep.diagrams.filter(x => x !== d) })} />{diagrams[d]}</label>)}</div>}
  </Dialog>;
}
