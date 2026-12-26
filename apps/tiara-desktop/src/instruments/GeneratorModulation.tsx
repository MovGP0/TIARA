import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { Field, type Change } from "./GeneratorFields";
import { defaultModulation, fmLimit, frequencyLimit, pwmLimit, type Modulation, type Sum, type Waveform } from "./generatorTypes";

function keyed(kind: Modulation["kind"])
{
  return kind === "ask" || kind === "fsk" || kind === "psk";
}

export function usesArbitrary(wave: Waveform)
{
  const mod = wave.modulation;
  return wave.shape === "arbitrary" || (wave.sum?.enabled && wave.sum.source === "arbitrary") ||
    (wave.mode === "modulation" && mod?.source === "internal" && !keyed(mod.kind) && mod.waveform === "arbitrary");
}

type Edit = (patch: Partial<Modulation>) => void;

function ExternalInput({ mod, edit }: { mod: Modulation; edit: Edit })
{
  const [draft, setDraft] = useState<string>();
  const digital = keyed(mod.kind);
  const text = draft ?? (digital ? mod.bits.map(Number).join("") : mod.externalVolts.join(", "));
  const tokens = text.trim().split(/\s*,\s*|\s+/);
  const items = digital ? tokens.join("").split("") : tokens;
  const valid = items.length >= 1 && items.length <= 8192 &&
    tokens.every(t => digital ? /^[01]+$/.test(t) : t !== "" && Math.abs(Number(t)) <= 5);
  function apply()
  {
    if (!valid) { return; }
    edit(digital ? { bits: items.map(bit => bit === "1") } : { externalVolts: items.map(Number) });
    setDraft(undefined);
  }
  return <div className="gen-samples">
    <div className="gen-input">
      <label>{digital ? "External bits" : "External voltages"}
        <textarea spellCheck={false} rows={1} value={text} aria-invalid={!valid}
          onChange={event => setDraft(event.target.value)} />
      </label>
      <PanelKey disabled={!valid || draft === undefined} onPress={apply}>Apply input</PanelKey>
    </div>
    <small role={valid ? undefined : "alert"}>Simulated input · Enter 1–8192 {digital ? "bits (0 or 1)" :
      "voltages from −5 to 5 V, separated by commas or spaces"}. Each sample is held until the next. The sequence repeats.</small>
  </div>;
}

function Parameters({ mod, wave, edit, change }: { mod: Modulation; wave: Waveform; edit: Edit; change: Change })
{
  switch (mod.kind)
  {
    case "am": return <>
      <Field label="AM depth" unit="%" min={0} max={120} value={mod.depthPercent}
        apply={depthPercent => edit({ depthPercent })} />
      <label className="gen-suppress">
        <input type="checkbox" checked={mod.suppressed} onChange={event => edit({ suppressed: event.target.checked })} />
        Suppress carrier
      </label>
    </>;
    case "fm": return <Field label="Frequency deviation" unit="Hz" min={0} max={fmLimit(wave)}
      value={mod.deviationHz} apply={deviationHz => edit({ deviationHz })} />;
    case "pm": return <Field label="Phase deviation" unit="°" min={0} max={360}
      value={mod.deviationDegrees} apply={deviationDegrees => edit({ deviationDegrees })} />;
    case "pwm": {
      const limit = pwmLimit(wave);
      const scale = 100 * wave.frequencyHz;
      return <>
        <Field label="Width deviation" unit="s" min={0} max={limit} value={mod.widthDeviationSeconds}
          apply={widthDeviationSeconds => edit({ widthDeviationSeconds })} />
        <Field label="Duty deviation" unit="%" min={0} max={limit * scale} value={mod.widthDeviationSeconds * scale}
          apply={dutyDeviationPercent => change({ dutyDeviationPercent })} />
      </>;
    }
    case "ask": return <Field label="Alternate amplitude" min={0} max={10} unit="V"
      value={mod.alternateVpp} apply={alternateVpp => edit({ alternateVpp })} />;
    case "fsk": return <Field label="Hop frequency" min={1e-6} max={frequencyLimit[wave.shape]} unit="Hz"
      value={mod.hopHz} apply={hopHz => edit({ hopHz })} />;
    case "psk": return <Field label="Alternate phase" min={0} max={360} unit="°"
      value={mod.alternateDegrees} apply={alternateDegrees => edit({ alternateDegrees })} />;
  }
}

function KeyLevels({ mod, wave }: { mod: Modulation; wave: Waveform })
{
  const ask = mod.kind === "ask";
  const fsk = mod.kind === "fsk";
  const base = ask ? Math.min(mod.alternateVpp, wave.amplitudeVpp) : fsk ? wave.frequencyHz : wave.phaseDegrees;
  const alternate = ask ? Math.max(mod.alternateVpp, wave.amplitudeVpp) : fsk ? mod.hopHz : mod.alternateDegrees;
  const level = (value: number) => readingText(value, ask ? "Vpp" : fsk ? "Hz" : "°");
  return <small>{mod.source === "internal" ? "Square key · 50% duty" : "External key"} · Low {level(mod.inverted ? alternate : base)}
    {" · High "}{level(mod.inverted ? base : alternate)}</small>;
}

export function ModulationControls({ wave, change }: { wave: Waveform; change: Change })
{
  const mod = wave.modulation ?? defaultModulation;
  const digital = keyed(mod.kind);
  const external = mod.source === "external";
  const pulse = wave.shape === "pulse";
  const edit: Edit = modulation => change({ modulation });
  return <div className="gen-section gen-source">
    <div className="gen-compact gen-three">
      <label>Modulation type<select disabled={pulse} value={mod.kind}
        onChange={event => edit({ kind: event.target.value as Modulation["kind"] })}>
        {["am", "fm", "pm", "pwm", "ask", "fsk", "psk"].map(kind =>
          <option key={kind} value={kind} disabled={(kind === "pwm") !== pulse}>{kind.toUpperCase()}</option>)}
      </select></label>
      <label>Modulation source<select value={mod.source}
        onChange={event => edit({ source: event.target.value as Modulation["source"] })}>
        <option value="internal">Internal</option><option value="external">External</option>
      </select></label>
      {digital ? <label>Polarity<select value={mod.inverted ? "negative" : "positive"}
        onChange={event => edit({ inverted: event.target.value === "negative" })}>
        <option value="positive">Positive</option><option value="negative">Negative</option>
      </select></label> : !external &&
        <label>Modulation waveform<select value={mod.waveform}
          onChange={event => edit({ waveform: event.target.value as Modulation["waveform"] })}>
          <option value="sine">Sine</option><option value="square">Square</option><option value="triangle">Triangle</option>
          <option value="upRamp">Up ramp</option><option value="downRamp">Down ramp</option>
          <option value="noise">Noise</option><option value="arbitrary">Arbitrary</option>
        </select></label>}
      {external ? <Field key="external" label="External rate" unit="Sa/s" min={0.002} max={1e6}
        value={mod.externalRateHz} apply={externalRateHz => edit({ externalRateHz })} /> :
        <Field key="internal" label={digital ? "Key rate" : "Modulation rate"} unit="Hz" min={0.002} max={1e6}
          value={mod.rateHz} apply={rateHz => edit({ rateHz })} />}
      <Parameters key={mod.kind} mod={mod} wave={wave} change={change} edit={edit} />
    </div>
    {digital && <KeyLevels wave={wave} mod={mod} />}
    {mod.kind === "fm" && wave.shape === "sine" && wave.frequencyHz + mod.deviationHz > frequencyLimit.sine &&
      <small>The FM excursion exceeds 25 MHz. Sine output is limited to 2 Vpp.</small>}
    {pulse && <small>PWM varies the pulse width in both directions. Select a different carrier for other modulation types.</small>}
    {external ? <ExternalInput key={String(digital)} mod={mod} edit={edit} /> : !digital &&
      (mod.waveform === "noise" ? <small>Noise · 32 held samples per modulation cycle.</small> :
       mod.waveform === "arbitrary" && <small>One cycle uses the channel’s arbitrary samples below.</small>)}
  </div>;
}

export function SumControls({ sum, change, amplitude }: { sum: Sum; change: Change; amplitude: number })
{
  return <div className="gen-section gen-source">
    <div className="gen-compact gen-three">
      <label>Sum source<select value={sum.source}
        onChange={event => change({ sum: { source: event.target.value as Sum["source"] } })}>
        <option value="sine">Sine</option><option value="square">Square</option><option value="ramp">Ramp</option>
        <option value="noise">Noise</option><option value="arbitrary">Arbitrary</option>
      </select></label>
      <Field label="Sum frequency" key={sum.source} unit="Hz" min={1e-6} max={frequencyLimit[sum.source]}
        value={sum.frequencyHz} apply={frequencyHz => change({ sum: { frequencyHz } })} />
      <Field label="Sum ratio" unit="%" min={0} max={100}
        value={sum.ratioPercent} apply={ratioPercent => change({ sum: { ratioPercent } })} />
    </div>
    <small>Added amplitude · {readingText(amplitude * sum.ratioPercent / 100, "Vpp")}
      {sum.source === "arbitrary" && " · Uses the channel’s arbitrary samples below."}
      {sum.source === "noise" && " · Noise samples at " + readingText(2 * sum.frequencyHz, "Sa/s")}</small>
  </div>;
}
