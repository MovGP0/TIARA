import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import { proteusOperatingPoint } from "../bridge";
import type { DcAssignment, Report } from "./Proteus";
import type { WiperAssignment } from "./Potentiometers";

export interface AnalysisProps
{
  report: Report;
  models: string[];
  drives: DcAssignment[];
  wipers: WiperAssignment[];
  blocked: boolean;
  net: number | null;
  trace: (net: number) => void;
  netName: (net: number) => string;
}

export function analogSelection({ report, drives, wipers, models, blocked }: AnalysisProps, source?: number, output?: number)
{
  const generators = new Set(report.dc?.map(g => g.device));
  const sources = report.devices.flatMap((d, i) =>
  {
    if (!generators.has(i) && d.model !== "VS" && d.model !== "IS") { return []; }
    const drive = drives.find(s => s.device === i)?.drive;
    const current = drive ? drive !== "voltage" : d.model === "IS";
    return [{ index: i, reference: d.reference, current, pins: d.pins }];
  });
  const ground = report.devices.find(d => d.model === "GND")?.pins[0]?.net;
  if (!sources.length || ground == null) { return null; }
  const input = sources.find(item => item.index === source) ?? sources[0];
  const outputs = report.nets.map((_, i) => i).filter(i => i !== ground);
  if (!outputs.length) { return null; }
  const target = output ?? outputs.find(i => !input.pins.some(p => p.net === i)) ?? outputs[0];
  const reason = blocked ? "Resolve the remaining project issues." :
    models.length !== (report.requirements?.length ?? 0) ? "Confirm a model for each group." :
    drives.length !== (report.dc?.length ?? 0) || wipers.length !== (report.wipers?.length ?? 0) ?
      "Complete the source and wiper settings." : "";
  return { sources, outputs, input, target, reason };
}

// The parent keys this panel by session and confirmed inputs. Late replies
// belong to the unmounted panel, even if the user reverts a change.
export function OperatingPoint({ report, models, drives, wipers, blocked, net, trace, netName }: AnalysisProps)
{
  const [values, setValues] = useState<number[]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function solve()
  {
    setBusy(true);
    setError("");
    setValues(undefined);
    try { setValues(await proteusOperatingPoint(report.session, models, drives, wipers)); }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  type Command = { type: "solve" } | { type: "trace"; net: number };
  return <Rsx<Command> view="ProteusOperatingPoint"
    snapshot={{ busy, error, values, net, names: report.nets.map((_, i) => netName(i)), blocked,
      models: models.length, required: report.requirements?.length, drives: drives.length,
      generators: report.dc?.length ?? 0, wipers: wipers.length, pots: report.wipers?.length ?? 0 }}
    send={command => command.type === "trace" ? trace(command.net) : void solve()} />;
}
