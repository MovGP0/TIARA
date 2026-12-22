import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { Preview, Shape, Waveform } from "./generatorTypes";

const shapes: Record<Shape, string> = {
  sine: "Sine", square: "Square", pulse: "Pulse", ramp: "Ramp", arbitrary: "Arbitrary", dc: "DC",
};
const frequencyLimit: Record<Shape, number> = {
  sine: 25e6, square: 25e6, pulse: 15e6, ramp: 500e3, arbitrary: 10e6, dc: 25e6,
};

export function GeneratorDisplay({ preview, selected }: { preview?: Preview; selected: number })
{
  if (!preview) { return null; }
  const { volts, durationSeconds, clipped } = preview;
  const high = Math.max(...volts);
  const low = Math.min(...volts);
  const extent = Math.max(Math.abs(high), Math.abs(low)) || 1;
  return <div className="gen-preview">
    <div><small>Preview · {readingText(durationSeconds, "s")}</small>
      {clipped && <strong role="status">Clipped</strong>}
      <span>{readingText(low, "V")} to {readingText(high, "V")}</span>
    </div>
    <svg viewBox="0 0 400 112" preserveAspectRatio="none" role="img" aria-label={"CH" + (selected + 1) + " waveform preview"}>
      <path d="M0 56h400M200 0v112" stroke="#718491" />
      <polyline className="vi-trace" data-channel={selected ? "ch2" : "ch1"} fill="none"
        points={volts.map((v, i) => (400 * i / (volts.length - 1)).toFixed(2) + "," + (56 - v / extent * 49).toFixed(2)).join(" ")} />
    </svg>
  </div>;
}

type Change = (change: Partial<Waveform>) => void;

function Samples({ wave, change }: { wave: Waveform; change: Change })
{
  const [draft, setDraft] = useState<string>();
  const text = draft ?? wave.samples.join(", ");
  const samples = text.trim().split(/[\s,]+/).map(Number);
  const valid = samples.length >= 8 && samples.length <= 4096 &&
    samples.every(value => Number.isFinite(value) && Math.abs(value) <= 1);
  return <div className="gen-samples">
    <label>Arbitrary samples<textarea rows={3} value={text} spellCheck={false} aria-invalid={!valid}
      onChange={event => setDraft(event.target.value)} /></label>
    <div className="gen-row">
      <small>Enter 8–4096 values from −1 to 1, separated by spaces or commas.</small>
      <PanelKey disabled={!valid || draft === undefined} onPress={() => { change({ samples }); setDraft(undefined); }}>
        Apply samples
      </PanelKey>
    </div>
  </div>;
}

export function GeneratorControls({ wave, change, disabled }: { wave: Waveform; change: Change; disabled: boolean })
{
  const { shape, mode, frequencyHz, loadOhms } = wave;
  const dc = shape === "dc";
  const maximum = frequencyLimit[shape];
  const ratio = { logarithmic: true, coarse: 2, fine: 1.05, disabled };
  function choose(next: Shape)
  {
    const continuous = next === "dc" || (next === "pulse" && mode === "sweep");
    change({ shape: next, mode: continuous ? "continuous" : mode });
  }
  return <fieldset disabled={disabled}>
    <div className="gen-row">
      {(Object.keys(shapes) as Shape[]).map(key =>
        <PanelKey key={key} pressed={shape === key} onPress={() => choose(key)}>{shapes[key]}</PanelKey>)}
    </div>
    <div className="gen-row">
      <PanelKey pressed={mode === "continuous"} onPress={() => change({ mode: "continuous" })}>Continuous</PanelKey>
      <PanelKey pressed={mode === "sweep"} disabled={dc || shape === "pulse"}
        onPress={() => change({ mode: "sweep" })}>Sweep</PanelKey>
      <PanelKey pressed={mode === "burst"} disabled={dc}
        onPress={() => change({ mode: "burst" })}>Burst</PanelKey>
    </div>
    <div className="gen-fields">
      {!dc && <>
        <Dial label="Frequency" unit="Hz" min={1e-6} max={maximum} {...ratio}
          value={frequencyHz} onChange={frequencyHz => change({ frequencyHz })} />
        <Dial label="Amplitude (Vpp)" unit="V" min={0} max={20} disabled={disabled}
          value={wave.amplitudeVpp} coarse={0.1} fine={0.001} onChange={amplitudeVpp => change({ amplitudeVpp })} />
      </>}
      <Dial label="Offset" unit="V" min={-10} max={10} disabled={disabled}
        value={wave.offsetVolts} coarse={0.1} fine={0.001} onChange={offsetVolts => change({ offsetVolts })} />
      {!dc && <Dial label="Phase" unit="°" min={-360} max={360} disabled={disabled}
        value={wave.phaseDegrees} coarse={15} fine={1} onChange={phaseDegrees => change({ phaseDegrees })} />}
      {(shape === "square" || shape === "pulse" || shape === "ramp") &&
        <Dial label={shape === "ramp" ? "Symmetry" : "Duty"} unit="%" min={0} max={100} disabled={disabled}
          value={wave.dutyPercent} coarse={5} fine={0.1} onChange={dutyPercent => change({ dutyPercent })} />}
      {shape === "ramp" && <PanelKey onPress={() => change({ dutyPercent: 50 })}>Triangle · 50%</PanelKey>}
      {mode === "sweep" && <>
        <Dial label="Stop frequency" unit="Hz" min={1e-6} max={maximum} {...ratio}
          value={wave.stopHz} onChange={stopHz => change({ stopHz })} />
        <Dial label="Sweep time" unit="s" min={0.001} max={500} {...ratio}
          value={wave.sweepSeconds} onChange={sweepSeconds => change({ sweepSeconds })} />
      </>}
      {mode === "burst" && <>
        <Dial label="Burst cycles" unit="" min={1} max={1e6} disabled={disabled}
          value={wave.burstCycles} coarse={10} fine={1} onChange={burstCycles => change({ burstCycles })} />
        <Dial label="Burst period" unit="s" min={1e-6} max={500} {...ratio}
          value={wave.burstPeriodSeconds} onChange={burstPeriodSeconds => change({ burstPeriodSeconds })} />
      </>}
      <label>Output load<select value={loadOhms === null ? "high" : "finite"}
        onChange={event => change({ loadOhms: event.target.value === "high" ? null : 50 })}>
        <option value="high">High Z</option><option value="finite">Resistive</option>
      </select></label>
      {loadOhms !== null && <Dial label="Load" unit="Ω" min={1} max={10000} disabled={disabled}
        value={loadOhms} coarse={10} fine={1} onChange={loadOhms => change({ loadOhms })} />}
    </div>
    {shape === "arbitrary" && <Samples wave={wave} change={change} />}
  </fieldset>;
}
