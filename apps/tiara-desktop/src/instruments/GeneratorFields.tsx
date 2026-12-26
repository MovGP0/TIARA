import { useId, useState } from "react";
import { parseQuantity, quantity } from "./controls/units";
import type { GeneratorEntry, GeneratorPatch, Harmonics, HarmonicOrder, Waveform } from "./generatorTypes";

export type Change = (patch: GeneratorPatch) => void;
export type Enter = (value: GeneratorEntry) => void;

function format(value: number, unit: string, compact = false)
{
  if (unit === "dBm") { return Number(value.toPrecision(compact ? 7 : 12)) + " dBm"; }
  if (!unit) { return String(value); }
  return quantity(value, unit, compact ? 8 : 12);
}

/** Show the value acknowledged by the generator between edits. */
export function Field({ label, unit = "", value, min, max, apply, disabled, compact, check, hasPendingEdit }: {
  label: string; unit?: string; value?: number | null; min: number; max: number; apply: (next: number) => void;
  hasPendingEdit?: () => boolean; disabled?: boolean; compact?: boolean; check?: (next: number) => string | undefined;
})
{
  const [draft, setDraft] = useState<string>();
  const id = useId();
  const shown = value == null ? "—" : format(value, unit, true);
  const next = draft === undefined ? undefined : parseQuantity(draft, unit);
  const error = draft === undefined || disabled ? undefined :
    next === undefined || next < min || next > max || (!unit && !Number.isInteger(next)) ?
      "Enter " + format(min, unit) + " to " + format(max, unit) + "." : check?.(next);
  function commit()
  {
    if (error || next === undefined || disabled) { return; }
    setDraft(undefined);
    // Only a settled readout can identify a redundant entry. An earlier
    // command may still change this linked value before this edit runs.
    if (hasPendingEdit?.() || (next !== value && next !== parseQuantity(shown, unit))) { apply(next); }
  }
  return <label className="gen-entry">
    <span className={compact ? "vi-sr" : undefined}>{label}</span>
    <input type="text" spellCheck={false} aria-label={label} disabled={disabled}
      aria-invalid={!!error} aria-describedby={error ? id : undefined}
      value={draft ?? shown} title={value == null ? undefined : format(value, unit)}
      onFocus={event => event.target.select()} onBlur={commit} onInput={event => setDraft(event.currentTarget.value)}
      onKeyDown={event =>
      {
        if (event.key === "Escape") { setDraft(undefined); }
        else if (event.key === "Enter") { commit(); }
        else { return; }
        event.preventDefault();
        event.stopPropagation();
      }} />
    {error && <small id={id} role="alert">{error}</small>}
  </label>;
}

export function Pulse({ wave, change, enter, hasPendingEdit }: {
  wave: Waveform; change: Change; enter: Enter; hasPendingEdit: () => boolean;
})
{
  const { frequencyHz, dutyPercent, riseSeconds = 10e-9, fallSeconds = 10e-9 } = wave;
  const period = 1 / frequencyHz;
  const width = dutyPercent / 100 / frequencyHz;
  const edgeMax = (other: number) => Math.min(0.625 * width, (period - width) / 0.625 - other);
  return <div className="gen-section">
    <div className="gen-compact gen-four">
      <Field label="Duty" unit="%" min={0.001} max={99.999} value={dutyPercent}
        apply={dutyPercent => change({ dutyPercent })} />
      <Field label="Pulse width" hasPendingEdit={hasPendingEdit} unit="s" min={Math.max(16e-9, period * 0.00001)} max={period * 0.99999}
        check={t => t >= period - 32e-9 ? "Leave more than 32 ns before the next pulse." : undefined}
        value={width} apply={widthSeconds => enter({ widthSeconds })} />
      <Field label="Rise time" unit="s" min={10e-9} max={edgeMax(fallSeconds)} value={riseSeconds}
        apply={riseSeconds => change({ riseSeconds })} />
      <Field label="Fall time" unit="s" min={10e-9} max={edgeMax(riseSeconds)} value={fallSeconds}
        apply={fallSeconds => change({ fallSeconds })} />
    </div>
    <small>Width at 50% · Rise 10–90% · Fall 90–10% · Each edge ≤ 62.5% of width</small>
  </div>;
}

const defaults: Harmonics = {
  selection: "even",
  orders: Array.from({ length: 7 }, (_, i) => ({ enabled: i === 0, amplitudeVpp: 0.1, phaseDegrees: 0 })),
};

function selected(settings: Harmonics, i: number)
{
  switch (settings.selection)
  {
    case "custom": return settings.orders[i].enabled;
    case "even": return i % 2 === 0;
    case "odd": return i % 2 === 1;
    case "all": return true;
  }
}

export function harmonicLimit(settings: Harmonics = defaults)
{
  return settings.orders.reduce((limit, row, i) =>
    selected(settings, i) && row.amplitudeVpp > 0 ? Math.min(limit, 25e6 / (i + 2)) : limit, 10e6);
}

export function Orders({ wave, change }: { wave: Waveform; change: Change })
{
  const settings = wave.harmonics ?? defaults;
  const { selection, orders } = settings;
  return <div className="gen-section">
    <div className="gen-harmonics">
      <label>Harmonic selection<select value={selection} onChange={event =>
        change({ harmonics: { ...settings, selection: event.target.value as Harmonics["selection"] } })}>
        <option value="even">Even</option><option value="odd">Odd</option>
        <option value="all">All</option><option value="custom">Custom</option>
      </select></label>
      <small>Amplitude and levels above set the fundamental. The highest active harmonic is limited to 25 MHz.</small>
    </div>
    <div className="gen-order gen-order-head"><span>Order</span><span>Frequency</span><span>Vpp</span><span>Phase</span></div>
    {orders.map((order, i) =>
    {
      const active = selected(settings, i);
      const name = "H" + (i + 2);
      const edit = (patch: Partial<HarmonicOrder>) =>
        change({ harmonics: { ...settings, orders: orders.map((o, n) => n === i ? { ...o, ...patch } : o) } });
      return <div className="gen-order" key={name} data-active={active}>
        <label><input type="checkbox" checked={active} disabled={selection !== "custom"} aria-label={name + " enabled"}
          onChange={event => edit({ enabled: event.target.checked })} />{name}</label>
        <span>{quantity(wave.frequencyHz * (i + 2), "Hz", 6)}</span>
        <Field compact disabled={!active} label={name + " amplitude"} min={0} max={20} unit="V"
          value={order.amplitudeVpp} apply={amplitudeVpp => edit({ amplitudeVpp })} />
        <Field compact disabled={!active} label={name + " phase"} min={-360} max={360} unit="°"
          value={order.phaseDegrees} apply={phaseDegrees => edit({ phaseDegrees })} />
      </div>;
    })}
  </div>;
}
