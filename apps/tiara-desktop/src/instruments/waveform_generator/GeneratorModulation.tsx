import { useState } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { Field, type Change } from "./GeneratorFields";
import { defaultModulation, fmLimit, frequencyLimit, pwmLimit, type Modulation, type Sum, type Waveform } from "../generatorTypes";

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
  type InputCommand = {type: "draft"; value: string} | {type: "apply"};
  return <Rsx view="WaveformExternal" snapshot={{digital, text, valid, dirty: draft !== undefined}}
    send={(cmd: InputCommand) => cmd.type === "draft" ? setDraft(cmd.value) : apply()} />;
}

function Parameters({ mod, wave, edit, change }: { mod: Modulation; wave: Waveform; edit: Edit; change: Change })
{
  switch (mod.kind)
  {
    case "am": return <>
      <Field label="AM depth" unit="%" min={0} max={120} value={mod.depthPercent}
        apply={depthPercent => edit({ depthPercent })} />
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

function keyLevels({ mod, wave }: { mod: Modulation; wave: Waveform })
{
  const ask = mod.kind === "ask";
  const fsk = mod.kind === "fsk";
  const base = ask ? Math.min(mod.alternateVpp, wave.amplitudeVpp) : fsk ? wave.frequencyHz : wave.phaseDegrees;
  const alternate = ask ? Math.max(mod.alternateVpp, wave.amplitudeVpp) : fsk ? mod.hopHz : mod.alternateDegrees;
  const level = (value: number) => readingText(value, ask ? "Vpp" : fsk ? "Hz" : "°");
  return [level(mod.inverted ? alternate : base), level(mod.inverted ? base : alternate)];
}

export function ModulationControls({ wave, change }: { wave: Waveform; change: Change })
{
  const mod = wave.modulation ?? defaultModulation;
  const digital = keyed(mod.kind);
  const external = mod.source === "external";
  const pulse = wave.shape === "pulse";
  const edit: Edit = modulation => change({ modulation });
  return <Rsx view="WaveformModulation" snapshot={{
    kind: mod.kind, source: mod.source, waveform: mod.waveform, pulse, inverted: mod.inverted,
    suppressed: mod.suppressed, levels: digital ? keyLevels({wave, mod}) : null,
    excursion: mod.kind === "fm" && wave.shape === "sine" && wave.frequencyHz + mod.deviationHz > frequencyLimit.sine,
  }} send={edit} slots={{
    fields: <>
      {external ? <Field key="external" label="External rate" unit="Sa/s" min={0.002} max={1e6}
        value={mod.externalRateHz} apply={externalRateHz => edit({ externalRateHz })} /> :
        <Field key="internal" label={digital ? "Key rate" : "Modulation rate"} unit="Hz" min={0.002} max={1e6}
          value={mod.rateHz} apply={rateHz => edit({ rateHz })} />}
      <Parameters key={mod.kind} mod={mod} wave={wave} change={change} edit={edit} />
    </>,
    input: external && <ExternalInput key={String(digital)} mod={mod} edit={edit} />,
  }} />;
}

export function SumControls({ sum, change, amplitude }: { sum: Sum; change: Change; amplitude: number })
{
  return <Rsx view="WaveformSum" snapshot={{
    source: sum.source, amplitude: readingText(amplitude * sum.ratioPercent / 100, "Vpp"),
    rate: readingText(2 * sum.frequencyHz, "Sa/s"),
  }} send={(patch: Partial<Sum>) => change({sum: patch})} slots={{fields: <>
      <Field label="Sum frequency" key={sum.source} unit="Hz" min={1e-6} max={frequencyLimit[sum.source]}
        value={sum.frequencyHz} apply={frequencyHz => change({ sum: { frequencyHz } })} />
      <Field label="Sum ratio" unit="%" min={0} max={100}
        value={sum.ratioPercent} apply={ratioPercent => change({ sum: { ratioPercent } })} />
  </>}} />;
}
