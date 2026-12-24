import { engineeringReading } from "../analysis-results/axes";
import type { Report } from "./Proteus";

export interface Wiper
{
  device: number;
  state: string;
  ohms: number;
  nets: [number, number, number];
  arms: [string | null, string | null];
}

export interface WiperAssignment { device: number; basisPoints: number }

function position(text: string)
{
  const match = /^(\d{1,2})(?:[.,](\d{1,2}))?$/.exec(text.trim());
  if (!match) { return null; }
  const points = 100 * Number(match[1]) + Number((match[2] ?? "").padEnd(2, "0"));
  return points || null;
}

type Entries = Record<number, string>;

export function assignments(wipers: Wiper[], entries: Entries): WiperAssignment[]
{
  return wipers.flatMap(({ device }) =>
  {
    const basisPoints = position(entries[device] ?? "");
    return basisPoints ? [{ device, basisPoints }] : [];
  });
}

interface Props
{
  report: Report;
  entries: Entries;
  update: (next: Entries) => void;
  net: number | null;
  trace: (net: number) => void;
}

export function Potentiometers({ report, entries, update, net, trace }: Props)
{
  return <section className="proteus-logic" aria-label="Linear potentiometers">
    <strong>Linear potentiometers</strong>
    <p>Enter the percentage of total resistance between pin 1 and wiper 2 (0.01–99.99%).
      Check the original circuit. The saved state has no verified percentage scale.</p>
    <p>TIARA creates fixed resistors. A wire across a section bypasses that resistor.</p>
    {report.wipers?.map(({ device, state, ohms, nets, arms }) =>
    {
      const ref = report.devices[device].reference;
      const text = entries[device] ?? "";
      const bps = position(text);
      const invalid = !!text && !bps;
      return <div key={device} className="proteus-drive proteus-pot">
        <div><strong>{ref}</strong><span>{engineeringReading(ohms, "Ω")} · State {state}</span></div>
        <div>{nets.map((node, pin) => <button key={pin} type="button" onClick={() => trace(node)}
          aria-pressed={net === node}>{pin === 1 ? "Wiper" : "Pin"} {pin + 1} · #{node + 1}</button>)}</div>
        <label><input aria-label={"Wiper percentage for " + ref} inputMode="decimal" placeholder="Position"
          value={text} aria-invalid={invalid} onChange={event => update({ ...entries, [device]: event.target.value })} />%</label>
        {invalid && <p role="alert">Use 0.01 to 99.99 with at most two decimal places.</p>}
        <div className="proteus-arms" aria-live="polite">
          {arms.map((name, i) => <span key={i}>
            {i + 1}–{i + 2} · {name ?? "Bypassed"}
            {name && bps && <strong> {engineeringReading(ohms * (i ? 10000 - bps : bps) / 10000, "Ω")}</strong>}
          </span>)}
        </div>
      </div>;
    })}
  </section>;
}
