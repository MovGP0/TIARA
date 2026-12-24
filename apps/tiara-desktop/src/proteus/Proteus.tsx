import { useState } from "react";
import { engineeringReading } from "../analysis-results/axes";
import { Dialog } from "../shared/Dialog";
import { GateTables, type GatePreview } from "./GateTables";
import { Potentiometers, assignments as wiperAssignments, type Wiper, type WiperAssignment } from "./Potentiometers";
import { ModelRequirements, modelFields, type ModelGroup } from "./ModelRequirements";
import type { Preview } from "./ModelPicker";
import { Transient } from "./Transient";
import { AcSweep } from "./AcSweep";
import { OperatingPoint } from "./OperatingPoint";
import "./proteus.css";

type DcDrive = "voltage" | "inject" | "sink";
export interface DcAssignment { device: number; drive: DcDrive }
interface DcContact { device: number; label: string; output: number; ground: number; inline: boolean }

function dcReading(value: string, unit: "V" | "A")
{
  // Preserve all source digits if a six-digit reading would round the setpoint.
  const level = Number(value);
  return Number(level.toPrecision(6)) === level ? engineeringReading(level, unit) : value + " " + unit;
}

interface Meter { name: string; shunt: [name: string, resistance: string] | null }

function MeterModel({ meter }: { meter: Meter })
{
  const [name, resistance] = meter.shunt ?? [];
  const ohms = resistance?.replace(/([a-zA-Z]?)$/, " $1").replace(" u", " µ");
  return <><strong>{meter.name}</strong> · DC voltmeter<br />
    <small>{name ? <>Parallel load {name} · {ohms}Ω</> : "No input load"}</small></>;
}

interface Device
{
  meter?: Meter;
  reference: string;
  device: string;
  value: string;
  model: string | null;
  issue: string | null;
  pins: { name: string; number: string; net: number | null }[];
}

interface LogicPart
{
  device: number;
  name: string;
  model: string;
  high: boolean | null;
  omitted: string | null;
}

export interface Report
{
  session: string;
  name: string;
  sheet: string;
  version: number;
  issues: string[];
  devices: Device[];
  nets: string[];
  gates: GatePreview[];
  drawing?: LogicPart[] | null;
  dc?: DcContact[];
  wipers?: Wiper[];
  requirements?: ModelGroup[];
}

interface Props
{
  report: Report;
  onClose: () => void;
  onConvert: (logicOnly: boolean, dcSources: DcAssignment[], wipers: WiperAssignment[]) => Promise<void>;
}

export function Proteus({ report, onClose, onConvert }: Props)
{
  const [query, setQuery] = useState("");
  const [net, setNet] = useState<number | null>(null);
  const [unresolved, setUnresolved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [logicOnly, setLogicOnly] = useState(false);
  const [choices, setChoices] = useState<Record<number, DcDrive | "">>({});
  const [selections, setSelections] = useState<Record<number, Preview | undefined>>({});
  const [positions, setPositions] = useState<Record<number, string>>({});
  const wipers = report.wipers ?? [];
  const settings = wiperAssignments(wipers, positions);
  const fixed = new Map(wipers.map(w => [w.device, w.arms.filter(Boolean).join(" + ")]));
  const confirmed = new Set(settings.map(w => w.device));
  const dc = report.dc ?? [];
  const assignments = dc.flatMap(({ device }) =>
  {
    const drive = choices[device];
    return drive ? [{ device, drive }] : [];
  });
  const plan = report.issues.length === 0 && report.drawing?.length ? report.drawing : null;
  const models = new Map(plan?.map(part => [part.device, part]));
  const groups = report.requirements ?? [];
  const dcProject = groups.length > 0 && !report.gates.length && groups.every(group =>
    group.source === "spice" ? group.units.every(unit => unit.primitive.endsWith(",DIODE")) :
      group.kind === "BIPOLAR" && group.units.every(unit => unit.primitive.endsWith(",NPN")));
  const tokens = groups.flatMap((_, i) => selections[i]?.token ?? []);
  const selectedModels = new Map<number, string>();
  report.requirements?.forEach((group, i) =>
  {
    const candidate = selections[i];
    if (candidate) { group.units.forEach(unit => selectedModels.set(unit.device, candidate.file)); }
  });
  const devices = report.devices.map((item, index) =>
  {
    const selected = selectedModels.get(index);
    if (selected) { return { ...item, issue: selected + (dcProject ? " selected · DC and AC" : " selected · simulation unavailable") }; }
    if (confirmed.has(index)) { return { ...item, model: fixed.get(index)!, issue: null }; }
    const drive = choices[index];
    if (drive)
    {
      const voltage = drive === "voltage";
      return { ...item, value: dcReading(item.value, voltage ? "V" : "A"), model: voltage ? "VS" : "IS", issue: null };
    }
    if (!plan) { return item; }
    const part = models.get(index);
    const model = part ? part.model + (part.high === null ? "" : part.high ? " · High" : " · Low") : "Ground return omitted";
    return { ...item, reference: part?.name ?? item.reference, model, issue: null };
  });
  const missing = devices.filter(item => item.issue).length;
  const pending = assignments.length < dc.length;
  const incomplete = settings.length < wipers.length;
  const blocked = incomplete || pending || missing > 0 || report.issues.length > 0 || (!!plan && !logicOnly);
  const analogBlocked = !!report.issues.length || devices.some((d, i) => d.issue && !selectedModels.has(i) &&
    !dc.some(source => source.device === i) && !fixed.has(i));
  const analog = !report.gates.length && !plan && (!groups.length || dcProject);
  const netName = (index: number) => "#" + (index + 1) + " · " + (report.nets[index] || "Unnamed");
  const fields = modelFields(report.requirements ?? []);
  const matches = devices.filter((item, index) =>
    (!unresolved || item.issue) && (net === null || item.pins.some(pin => pin.net === net)) &&
    [item.reference, item.device, item.value, fixed.get(index) ?? "", item.meter?.name ?? "", ...(item.meter?.shunt ?? []),
      selectedModels.get(index) ?? "", ...(fields.get(index) ?? [])].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));

  function trace(index: number | null)
  {
    setNet(net === index ? null : index);
    setQuery("");
    setUnresolved(false);
  }

  async function convert()
  {
    setError(""); setBusy(true);
    try { await onConvert(!!plan && logicOnly, assignments, settings); }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  return <Dialog title="Import Proteus project" className="proteus-import" busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel={plan ? "Open logic copy" : "Open as TSC"} submitDisabled={blocked}
    onCancel={onClose} onSubmit={() => void convert()} initialFocus='input[type="search"]'
    onKeyDown={event => { if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); } }}>
    <div className="proteus-file"><strong>{report.name}</strong>
      <span>{report.sheet} · File version {report.version} · {report.nets.length} {report.nets.length === 1 ? "net" : "nets"}</span></div>
    {report.gates.length > 0 && <GateTables gates={report.gates} devices={report.devices} trace={trace} />}
    {plan && <section className="proteus-logic" aria-label="Logic conversion">
      <label><input type="checkbox" checked={logicOnly} onChange={event => setLogicOnly(event.target.checked)} />
        Create an editable logic-only TSC</label>
      <p>Each LED becomes a logic indicator on its anode. The copy omits the LED load and ground return.
        Switches start at the saved levels (0 V or 5 V). Gate delays follow TIARA’s TTL models.</p>
      {devices.some(item => item.device === "LOGICTOGGLE") &&
        <p>Momentary toggles become switches that hold their level until you change it.</p>}
      <details>
        <summary>LED parameters excluded from simulation</summary>
        {plan.filter(part => part.omitted).map(part => <p key={part.device}><strong>{part.name}</strong> · {part.omitted}</p>)}
      </details>
    </section>}
    {dc.length > 0 && <section className="proteus-logic proteus-dc" aria-label="DC generators">
      <strong>DC generators</strong>
      <p>Check the source type in Proteus. The stored value has no unit. Choose how each source drives the output relative to GND.</p>
      {dc.map(({ device, output, ground, inline, label }) =>
      {
        const part = report.devices[device];
        return <div key={device} className="proteus-drive">
          <div><strong>{part.reference}</strong>{label && <span>Label “{label}”</span>}<span>Value {part.value}</span></div>
          <div>
            <button type="button" aria-pressed={net === output} onClick={() => trace(output)}>Output #{output + 1}</button>
            <button type="button" aria-pressed={net === ground} onClick={() => trace(ground)}>GND #{ground + 1}</button>
          </div>
          <select aria-label={"DC source for " + part.reference} value={choices[device] ?? ""} onChange={event =>
          {
            setChoices({ ...choices, [device]: event.target.value as DcDrive | "" });
            setUnresolved(false);
          }}>
            <option value="">Choose source…</option>
            <option value="voltage">Voltage · {dcReading(part.value, "V")} at output</option>
            <option value="inject">Current · {dcReading(part.value, "A")} from GND to output</option>
            <option value="sink">Current · {dcReading(part.value, "A")} from output to GND</option>
          </select>
          {inline && <p>Both wire segments will be driven together. Leave this unassigned if <strong>Isolate Before</strong> is enabled in Proteus.</p>}
        </div>;
      })}
    </section>}
    {wipers.length > 0 && <Potentiometers report={report} entries={positions} net={net} trace={trace}
      update={next => { setPositions(next); setUnresolved(false); }} />}
    <ModelRequirements report={report} net={net} trace={trace} selections={selections}
      onSelect={(index, candidate) => setSelections(current => ({ ...current, [index]: candidate }))} />
    {dcProject && <OperatingPoint key={JSON.stringify([report.session, tokens, assignments, settings])}
      report={report} models={tokens} drives={assignments} wipers={settings} net={net} trace={trace} netName={netName}
      blocked={analogBlocked} />}
    {analog && <AcSweep key={report.session} report={report} models={tokens} drives={assignments} wipers={settings}
      blocked={analogBlocked} net={net} trace={trace} netName={netName} />}
    {analog && <Transient key={"time:" + report.session} report={report} models={tokens} drives={assignments} wipers={settings}
      blocked={analogBlocked} net={net} trace={trace} netName={netName} />}
    <div className="proteus-filters">
      <input type="search" aria-label="Find device" placeholder={fields.size ? "Device, model, library or pin" : "Reference, device or value"} value={query} onChange={event => setQuery(event.target.value)} />
      <select aria-label="Trace net" value={net ?? ""} onChange={event => setNet(event.target.value === "" ? null : Number(event.target.value))}>
        <option value="">All nets</option>
        {report.nets.map((_, i) => <option key={i} value={i}>{netName(i)}</option>)}
      </select>
      {!plan && <label><input type="checkbox" checked={unresolved} disabled={!missing} onChange={e => setUnresolved(e.target.checked)} /> {dcProject ? "Missing TSC model" : "Unresolved"} ({missing})</label>}
    </div>
    <div className="proteus-table"><table aria-label="Proteus connections">
      <thead><tr><th>{plan ? "TSC label" : "Reference"}</th><th>Device</th><th>Value</th><th>Pin → net</th><th>{plan ? "Logic copy" : "Native model"}</th></tr></thead>
      <tbody>{matches.map((item, index) => <tr key={index}>
        <th scope="row">{item.reference || "—"}</th><td>{item.device}</td><td>{item.value || "—"}</td>
        <td>{item.pins.map((pin, i) => <div key={i}>
          <span>{pin.name || "Pin " + (i + 1)}{pin.number && pin.number !== pin.name ? " (" + pin.number + ")" : ""}</span>
          {pin.net === null ? <small>Unconnected</small> :
            <button type="button" aria-pressed={net === pin.net} onClick={() => trace(pin.net)}>{netName(pin.net)}</button>}
        </div>)}</td>
        <td>{item.issue ? <span className="proteus-gap">{item.issue}</span> : item.meter ? <MeterModel meter={item.meter} /> : item.model}</td>
      </tr>)}</tbody>
    </table>{!matches.length && <p>No matching devices</p>}</div>
    {report.issues.map(issue => <div className="proteus-gap" key={issue}>{issue}</div>)}
    {report.gates.length > 0 && !blocked && <p>Opens a new TSC with 5 V high/low switches, TTL gates and logic indicators.
      Edit a switch in Properties to save its level. Digital Step-by-Step changes are temporary. Timing uses the TIARA gate models.</p>}
    {plan && <p>The table shows the original connections. Use Properties in the new circuit to change saved switch levels.</p>}
    {!plan && report.gates.length === 0 && <p>{pending ? "Choose a source for every DC generator to continue." : incomplete ?
      "Enter a fixed position for every potentiometer to continue." : dcProject ?
      "DC results stay in this dialog. TIARA cannot save external models in a TSC." : selectedModels.size ? "The model selections are for review. Conversion requires native simulation support." : blocked ? "Resolve the listed issues in Proteus and reopen the project to convert it." :
      "Opens a new, editable circuit using stock symbols and automatic wiring. The original layout, artwork and firmware stay in the Proteus file."}</p>}
  </Dialog>;
}
