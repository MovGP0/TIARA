import type { Point } from "./types";
import type { AcBaseFunction } from "./analysis";
import type { LiveImpedance } from "./interactive/types";

export interface NodalProbeTarget
{
  resultId: string;
  at: Point;
  wire?: number;
  part?: number;
}

interface AcValues { frequency: number; rms: number; peak: number; real: number; imaginary: number; basis: AcBaseFunction; phase: number | null; reference: string | null; relativePhase: number | null }
interface ComplexQuantity { real: number; imaginary: number; magnitude: number; phase: number }

export type NodalVoltageReading =
  | { kind: "dc"; node: string; voltage: number }
  | ({ kind: "ac"; node: string } & AcValues)
  | { kind: "dcMeter"; meter: string; unit: string; value: number }
  | ({ kind: "acMeter"; meter: string; unit: string } & AcValues)
  | { kind: "acPower"; meter: string; frequency: number; watts: number; vars: number; voltAmperes: number; phase: number | null; powerFactor: number | null }
  | { kind: "impedance"; meter: string; frequency: number | null; impedance: ComplexQuantity | null; admittance: ComplexQuantity | null };

const number = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 6, useGrouping: false });
function display(value: number): string
{
  if (value === 0) { return "0"; }
  return Math.abs(value) < 0.001 || Math.abs(value) >= 1e6 ? value.toExponential(5) : number.format(value);
}

function complexQuantity(name: string, value: ComplexQuantity | null, unit: string)
{
  if (value == null) { return <span>{name} ∞ {unit}</span>; }
  const sign = value.imaginary < 0 ? "−" : "+";
  return <span>{name} {display(value.real)} {sign} j{display(Math.abs(value.imaginary))} {unit}
    {" · "}{display(value.magnitude)} {unit}{value.magnitude !== 0 ? ` ∠ ${display(value.phase)}°` : ""}</span>;
}

function Readout({ reading }: { reading: NodalVoltageReading })
{
  if (reading.kind === "impedance")
  {
    const { meter, frequency, impedance, admittance } = reading;
    if (frequency == null)
    {
      return <><strong>{meter}</strong><span>{impedance == null ? "Open circuit (∞ Ω)" : `${display(impedance.real)} Ω`}</span></>;
    }
    return <><strong>{meter}</strong><span>{display(frequency)} Hz</span>
      {impedance == null ? <span>Open circuit</span> : admittance == null ? <span>Short circuit</span> : null}
      {complexQuantity("Z", impedance, "Ω")}
      {complexQuantity("Y", admittance, "S")}</>;
  }
  if (reading.kind === "acPower")
  {
    return <><strong>{reading.meter}</strong>
      <span>{display(reading.frequency)} Hz</span>
      <span>{display(reading.watts)} W</span>
      <span>{display(reading.vars)} var</span>
      <span>{display(reading.voltAmperes)} VA</span>
      <span>{reading.phase == null ? "Phase undefined" : `${display(reading.phase)}°`}</span>
      <span>Power factor {reading.powerFactor == null ? "undefined" : display(reading.powerFactor)}</span></>;
  }
  const label = "meter" in reading ? reading.meter : `Node ${reading.node}`;
  const unit = "unit" in reading ? reading.unit : "V";
  if (reading.kind === "dc" || reading.kind === "dcMeter")
  {
    const value = reading.kind === "dc" ? reading.voltage : reading.value;
    return <><strong>{label}</strong><span>{display(value)} {unit} DC</span></>;
  }
  return <><strong>{label}</strong>
    <span>{display(reading.frequency)} Hz</span>
    <span>{display(reading.peak)} {unit} peak</span>
    <span>{display(reading.rms)} {unit} RMS</span>
    <span>{display(reading.real)} {unit} real</span>
    <span>{display(reading.imaginary)} {unit} imaginary</span>
    <span>{reading.phase == null ? "Phase undefined" : `${display(reading.phase)}° (${reading.basis} basis)`}</span>
    {reading.reference != null && reading.relativePhase != null &&
      <span>{display(reading.relativePhase)}° relative to {reading.reference}</span>}</>;
}

export function meterValue({ impedance, admittance }: LiveImpedance): string
{
  if (!impedance) { return "Open"; }
  if (!admittance) { return "Short"; }
  return `${display(impedance.magnitude)} Ω ∠ ${display(impedance.phase)}°`;
}

export function LiveImpedances({ readings }: { readings: LiveImpedance[] })
{
  return <section className="live-impedances" aria-label="Live AC impedance readings" aria-live="polite">
    {readings.map((reading) => <div key={reading.id} data-meter-id={reading.id}>
      <Readout reading={{ ...reading, kind: "impedance" }} />
    </div>)}
  </section>;
}

export function NodalProbe({ reading, sourceCurrent, locate, onClose }: { locate?: boolean; reading: NodalVoltageReading | string | null; sourceCurrent: boolean; onClose: () => void })
{
  const prompt = locate ? "Click a wire or terminal to find its node, or a component to highlight its results." : sourceCurrent
    ? "Click a wire or terminal for voltage, a voltage source body for current, or a meter for its reading."
    : "Click a wire or terminal for voltage, or click a meter to read it.";
  return <section className="nodal-probe" aria-label={locate ? "Table locator" : "Voltage probe"}>
    <div role="status">
      {reading == null ? prompt :
        typeof reading === "string" ? reading : <Readout reading={reading} />}
    </div>
    <button aria-label={locate ? "Exit table locator" : "Exit voltage probe"} onClick={onClose}>Done</button>
  </section>;
}
