import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { downloadCsv } from "./csv";
import { LoadField } from "./LoadField";
import type { LoadSettings } from "./powerTypes";
import "./load-waveform.css";

type Sample = { atPs: number; volts: number; amperes: number; gap: boolean };
type Data = "current" | "voltage" | "power" | "resistance";
type View = { mode: "roll" | "fast"; seconds: number; quantity: Data };
export type WaveformPanel = View & { enabled: boolean; paused: boolean; samples: Sample[] };
export type WaveformControl = { enabled: boolean } | { paused: boolean } | { view: View };

const units = { current: "A", voltage: "V", resistance: "Ω", power: "W" };
const fastMs = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100];

function resistance({ volts, amperes }: Sample)
{
  const ohms = volts / amperes;
  return Number.isFinite(ohms) ? ohms : null;
}

function measured(point: Sample, data: Data)
{
  switch (data)
  {
    case "current": return point.amperes;
    case "voltage": return point.volts;
    case "resistance": return resistance(point);
    case "power": return point.volts * point.amperes;
  }
}

function capture(samples: Sample[])
{
  downloadCsv("load-waveform.csv", "time_ps,time_s,volts,amperes,watts,ohms,gap",
    samples.map(p => [p.atPs, p.atPs / 1e12, p.volts, p.amperes, p.volts * p.amperes, resistance(p) ?? "", Number(p.gap)]));
}

function time(seconds: number)
{
  if (seconds >= 7200) { return Number((seconds / 3600).toPrecision(4)) + " h"; }
  if (seconds >= 120) { return Number((seconds / 60).toPrecision(4)) + " min"; }
  return readingText(seconds, "s");
}

function Trace({ samples, quantity, seconds }: WaveformPanel)
{
  const end = samples.at(-1)?.atPs ?? 0;
  const values = samples.map(p => measured(p, quantity));
  const finite = values.filter(v => v != null);
  const low = Math.min(0, ...finite);
  const high = Math.max(0, ...finite) || (low < 0 ? 0 : 1);
  const path: string[] = [];
  let previous = false;
  const markers: [number, number][] = [];
  samples.forEach((point, index) =>
  {
    const value = values[index];
    if (value == null) { previous = false; return; }
    const x = 432 - (end - point.atPs) / (seconds * 1e12) * 360;
    const y = 116 - (value - low) / (high - low) * 100;
    const connected = previous && !point.gap;
    path.push((connected ? "L" : "M") + x.toFixed(2) + "," + y.toFixed(2));
    // An isolated move draws no stroke. Mark a single-point segment
    // explicitly, including resistance samples between zero currents.
    if (index === samples.length - 1 || (!connected && (values[index + 1] == null || samples[index + 1]?.gap)))
    {
      markers.push([x, y]);
    }
    previous = true;
  });
  return <svg viewBox="0 0 448 144" role="img" aria-label={"Load " + quantity + " over " + time(seconds)}>
    {Array.from({ length: 9 }, (_, i) => <line key={i} x1={72 + 45 * i} x2={72 + 45 * i} y1="16" y2="116" />)}
    {Array.from({ length: 5 }, (_, i) => <line key={i} x1="72" x2="432" y1={16 + 25 * i} y2={16 + 25 * i} />)}
    {[high, (high + low) / 2, low].map((v, i) =>
      <text key={i} x="66" y={20 + 50 * i} textAnchor="end">{readingText(v, units[quantity])}</text>)}
    <text x="72" y="136">−{time(seconds)}</text>
    <text x="252" y="136" textAnchor="middle">−{time(seconds / 2)}</text>
    <text x="432" y="136" textAnchor="end">0 s</text>
    {path.length ? <>
      <path d={path.join(" ")} fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" />
      {markers.map(([x, y], i) => <circle key={i} cx={x} cy={y} r="2.6" fill="currentColor" />)}
    </> : <text textAnchor="middle" x="252" y="61">{samples.length ? "No finite values" : "Waiting for input"}</text>}
  </svg>;
}

export function LoadWaveform({ waveform, settings, display }: {
  waveform?: WaveformPanel; settings: LoadSettings; display: (control: WaveformControl) => void;
})
{
  const continuous = settings.dynamic && (settings.program?.kind ?? "continuous") === "continuous";
  function view(patch: Partial<View>)
  {
    if (!waveform) { return; }
    const { mode, seconds, quantity } = waveform;
    display({ view: { mode, seconds, quantity, ...patch } });
  }
  const enabled = !!waveform?.enabled;
  return <div className="load-waveform" data-quantity={waveform?.quantity}>
    <div className="power-keys">
      <PanelKey pressed={enabled} onPress={() => display({ enabled: !enabled })}>Waveform</PanelKey>
      {waveform?.enabled && <>
        <PanelKey pressed={waveform.paused} onPress={() => display({ paused: !waveform.paused })}>
          {waveform.paused ? "Resume display" : "Pause display"}
        </PanelKey>
        <PanelKey disabled={!waveform.samples.length} onPress={() => capture(waveform.samples)}>Capture CSV</PanelKey>
      </>}
    </div>
    {waveform?.enabled && <>
      <div className="load-wave-display">
        <div><b>{waveform.paused ? "PAUSED" : waveform.mode.toUpperCase()}</b>
          <span>{waveform.samples.length} points · t = {time((waveform.samples.at(-1)?.atPs ?? 0) / 1e12)}</span></div>
        <Trace {...waveform} />
      </div>
      <div className="load-wave-options">
        <label>Display mode<select disabled={!continuous} value={waveform.mode} onChange={event =>
          view(event.target.value === "fast" ? { mode: "fast", seconds: 0.005 } : { mode: "roll", seconds: 8 })}>
          <option value="roll">Roll</option>
          {continuous && <option value="fast">Fast</option>}
        </select></label>
        <label>Waveform data<select value={waveform.quantity} onChange={event => view({ quantity: event.target.value as Data })}>
          <option value="current">Current</option>
          <option value="voltage">Voltage</option>
          {!continuous && <><option value="power">Power</option><option value="resistance">Resistance</option></>}
        </select></label>
        {waveform.mode === "fast" ? <label>Time range<select value={waveform.seconds}
          onChange={event => view({ seconds: Number(event.target.value) })}>
          {fastMs.map(ms => <option key={ms} value={ms / 1000}>{ms} ms</option>)}
        </select></label> :
          <LoadField label="Time range" min={8} max={288000} unit="s" value={waveform.seconds} change={seconds => view({ seconds })} />}
      </div>
    </>}
  </div>;
}
