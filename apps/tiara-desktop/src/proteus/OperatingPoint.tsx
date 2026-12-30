import { useState } from "react";
import { engineeringReading } from "../analysis-results/axes";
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
  const [values, setValues] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const reason = blocked ? "Resolve the remaining project issues before running DC." :
    models.length !== report.requirements?.length ? "Confirm a model for each group." :
    drives.length !== (report.dc?.length ?? 0) || wipers.length !== (report.wipers?.length ?? 0) ?
      "Complete the source and wiper settings." : "";

  async function solve()
  {
    setBusy(true);
    setError("");
    setValues([]);
    try
    {
      const result = await proteusOperatingPoint(report.session, models, drives, wipers);
      if (result.length !== report.nets.length || !result.every(Number.isFinite))
      {
        throw new Error("Missing or invalid net voltage.");
      }
      setValues(result);
    }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  return <section aria-label="DC operating point" className="proteus-logic proteus-bias">
    <div className="proteus-drive">
      <button type="button" disabled={busy || !!reason} onClick={() => void solve()}>
        {busy ? "Solving…" : "Run DC operating point"}
      </button>
      <span>{reason || (values.length ? "Voltages relative to GND · Select a net to trace its connections." :
        "TIARA Spice uses the confirmed models and source settings.")}</span>
    </div>
    {error && <p role="alert" className="proteus-gap">{error}</p>}
    {!!values.length && <div className="proteus-drive proteus-voltages" aria-live="polite">
      {values.map((v, i) => <button key={i} type="button" aria-pressed={net === i} onClick={() => trace(i)}>
        <span>{netName(i)}</span><strong>{engineeringReading(v, "V")}</strong>
      </button>)}
    </div>}
  </section>;
}
