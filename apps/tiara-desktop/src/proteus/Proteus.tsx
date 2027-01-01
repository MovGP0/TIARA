import { useMemo, useState } from "react";
import { Rsx } from "../instruments/Rsx";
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


interface ImportCommand
{
  blocked: boolean;
  logicOnly: boolean;
  submitLabel: string;
  drives: DcAssignment[];
  models: string[];
  analogBlocked: boolean;
  net: number | null;
  names: string[];
}

export function Proteus(props: Props)
{
  return <Project key={props.report.session} {...props} />;
}

function Project({ report, onClose, onConvert }: Props)
{
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [plan, setPlan] = useState<ImportCommand>();
  const [selections, setSelections] = useState<Record<number, Preview | undefined>>({});
  const [positions, setPositions] = useState<Record<number, string>>({});
  const [traceEvent, setTraceEvent] = useState({ sequence: 0, index: null as number | null });
  const trace = (index: number | null) => setTraceEvent(event => ({ sequence: event.sequence + 1, index }));
  const settings = wiperAssignments(report.wipers ?? [], positions);
  const source = useMemo(() => ({
    ...report,
    gates: report.gates.length,
    fields: Object.fromEntries(modelFields(report.requirements ?? [])),
    dc: report.dc?.map(contact => {
      const value = report.devices[contact.device].value;
      return { ...contact, voltage: dcReading(value, "V"), current: dcReading(value, "A") };
    }),
  }), [report]);
  const net = plan?.net ?? null;
  const analysis = plan && {
    report, models: plan.models, drives: plan.drives, wipers: settings, blocked: plan.analogBlocked,
    net, trace, netName: (index: number) => plan.names[index],
  };

  async function convert()
  {
    if (!plan || plan.blocked) { return; }
    setError(""); setBusy(true);
    try { await onConvert(plan.logicOnly, plan.drives, settings); }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  return <Dialog title="Import Proteus project" className="proteus-import" busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel={plan?.submitLabel ?? "Open as TSC"} submitDisabled={!plan || plan.blocked}
    onCancel={onClose} onSubmit={() => void convert()} initialFocus='input[type="search"]'
    onKeyDown={event => { if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); } }}>
    <Rsx<ImportCommand> view="Proteus" send={setPlan}
      snapshot={{ source, selections, positions, settings, traceEvent }}
      slots={{
        gates: <GateTables gates={report.gates} devices={report.devices} trace={trace} />,
        wipers: <Potentiometers report={report} entries={positions} net={net} trace={trace} update={setPositions} />,
        models: <ModelRequirements report={report} net={net} trace={trace} selections={selections}
          onSelect={(index, candidate) => setSelections(current => ({ ...current, [index]: candidate }))} />,
        operating: analysis && <OperatingPoint key={JSON.stringify([report.session, analysis.models, analysis.drives, settings])} {...analysis} />,
        ac: analysis && <AcSweep {...analysis} />,
        time: analysis && <Transient {...analysis} />,
      }} />
  </Dialog>;
}
