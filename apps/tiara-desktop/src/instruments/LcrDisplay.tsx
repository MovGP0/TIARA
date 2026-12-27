import type { LcrPanel } from "./lcrTypes";
import { Indicator } from "./controls/PanelControls";
import { angleText } from "./LcrFormat";
import { readingText } from "./controls/units";

const frequencies = { hz100: "100 Hz", hz120: "120 Hz", khz1: "1 kHz", khz10: "10 kHz", khz100: "100 kHz" };
const symbols = { auto: "Ai", resistance: "R", inductance: "L", capacitance: "C", impedance: "Z", esr: "ESR", dcr: "DCR" };
const messages = { unavailable: "—", open: "Open", short: "Short" };
const percent = { one: 1, five: 5, ten: 10, twenty: 20 };

export function LcrDisplay({ panel }: { panel: LcrPanel })
{
  const { profile, display, resolution, recording, comparison, nullReference, verdict, prompt } = panel;
  const { settings, representation, angle } = profile;
  const kind = display?.function ?? settings.function;
  const unit = kind === "inductance" ? "H" : kind === "capacitance" ? "F" : "Ω";
  const format = (n: number) => readingText(n, unit);
  const primary = display?.primary;
  const secondary = display?.secondary;
  const secondaryText = secondary && (secondary[1].type === "number"
    ? secondary[0] === "phase" ? angleText(secondary[1].value, angle) : readingText(secondary[1].value, "")
    : messages[secondary[1].type]);
  const z = representation !== "component" && !prompt && primary?.type === "number" && display?.impedance;
  const component = !primary ? "—" : primary.type === "number" ? format(primary.value) : messages[primary.type];
  const ohms = (value: number) => readingText(value, "Ω");
  const model = display?.model ?? settings.model;
  const limits = comparison?.type === "limits" && comparison.value;
  const bounds = limits && (limits.type === "factory" ? panel.factory : profile.limits)[limits.value - 1];
  const waiting = panel.hold === "waiting";
  return <div className="vi-screen lcr-screen">
    <Indicator state={prompt ? "connecting" : panel.hold === "live" ? "live" : "held"} />
    <b>{kind === "dcr" ? "DC" : frequencies[settings.frequency]}</b>
    <small>{settings.function === "auto" && "Ai · "}{symbols[kind]}
      {!["auto", "esr", "dcr"].includes(kind) && (model === "series" ? " series" : " parallel")}
      {panel.calibrated && " · Cal"}</small>
    <output className={z ? "lcr-coordinates" : undefined}>{prompt ? "CAL " + prompt.toUpperCase() : !z ? component :
      representation === "polar" ? <>{ohms(z.magnitude)}<br />∠ {angleText(z.phase, angle)}</> :
        <>{ohms(z.real)}<br />{z.imaginary < 0 ? "−" : "+"} j{ohms(Math.abs(z.imaginary))}</>}</output>
    {!prompt && !z && representation !== "component" && primary?.type === "number" &&
      <small>Component reading · AC coordinates unavailable</small>}
    {z && kind !== "impedance" && <span>{symbols[kind]} {component}</span>}
    {!prompt && secondary && !(z && representation === "polar" && secondary[0] === "phase") && <span>{{ dissipation: "D", quality: "Q", phase: "θ" }[secondary[0]]} {secondaryText}</span>}
    {recording && <small>REC · {recording} · {panel.samples} {panel.samples === 1 ? "sample" : "samples"}</small>}
    {!prompt && (waiting || panel.pending) && <small className="lcr-pending" role="status">
      {waiting ? "Next" : "REC"} pending · Waiting for a stable reading
    </small>}
    {nullReference !== null && <small>Null · {format(nullReference)}</small>}
    {limits && bounds && <small>{limits.type === "factory" ? "F" : "U"}{limits.value} · {bounds.low}–{bounds.high} counts</small>}
    {comparison?.type === "tolerance" && resolution !== null &&
      <small>±{percent[comparison.value.percent]}% · Ref {format(comparison.value.reference * resolution)}</small>}
    {verdict && <strong data-verdict={verdict}>{verdict.toUpperCase()}</strong>}
  </div>;
}
