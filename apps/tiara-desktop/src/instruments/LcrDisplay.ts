import type { LcrPanel } from "./lcrTypes";
import { angleText } from "./LcrFormat";
import { readingText } from "./controls/units";

const frequencies = { hz100: "100 Hz", hz120: "120 Hz", khz1: "1 kHz", khz10: "10 kHz", khz100: "100 kHz" };
const symbols = { auto: "Ai", resistance: "R", inductance: "L", capacitance: "C", impedance: "Z", esr: "ESR", dcr: "DCR" };
const messages = { unavailable: "—", open: "Open", short: "Short" };
const percent = { one: 1, five: 5, ten: 10, twenty: 20 };

export function readout(panel: LcrPanel)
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
  const details: string[] = [];
  if (!prompt && !z && representation !== "component" && primary?.type === "number") {
    details.push("Component reading · AC coordinates unavailable");
  }
  if (z && kind !== "impedance") { details.push(symbols[kind] + " " + component); }
  if (!prompt && secondary && !(z && representation === "polar" && secondary[0] === "phase")) {
    details.push({ dissipation: "D", quality: "Q", phase: "θ" }[secondary[0]] + " " + secondaryText);
  }
  if (recording) { details.push("REC · " + recording + " · " + panel.samples + (panel.samples === 1 ? " sample" : " samples")); }
  if (nullReference !== null) { details.push("Null · " + format(nullReference)); }
  if (limits && bounds) { details.push((limits.type === "factory" ? "F" : "U") + limits.value + " · " + bounds.low + "–" + bounds.high + " counts"); }
  if (comparison?.type === "tolerance" && resolution !== null) {
    details.push("±" + percent[comparison.value.percent] + "% · Ref " + format(comparison.value.reference * resolution));
  }
  return {
    status: prompt ? "connecting" : panel.hold === "live" ? "live" : "held",
    frequency: kind === "dcr" ? "DC" : frequencies[settings.frequency],
    description: (settings.function === "auto" ? "Ai · " : "") + symbols[kind] +
      (["auto", "esr", "dcr"].includes(kind) ? "" : " " + model) + (panel.calibrated ? " · Cal" : ""),
    primary: prompt ? "CAL " + prompt.toUpperCase() : !z ? component : ohms(representation === "polar" ? z.magnitude : z.real),
    coordinate: !z ? null : representation === "polar" ? "∠ " + angleText(z.phase, angle) :
      (z.imaginary < 0 ? "−" : "+") + " j" + ohms(Math.abs(z.imaginary)),
    details, verdict, pending: !prompt && (waiting || panel.pending) ? waiting ? "Next" : "REC" : null,
  };
}
