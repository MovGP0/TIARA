import { parseQuantity } from "./controls/units";

export type Device = "diode" | "npn" | "pnp";
export type Mode = "diode" | "input" | "output" | "transfer";
export interface SweepRequest
{
  device: Device;
  mode: Mode;
  startV: number;
  stopV: number;
  points: number;
  temperaturesC: number[];
  biases: number[];
  saturationA: number;
  emission: number;
  beta: number;
  betaExponent: number;
  earlyV: number;
}
export interface Curve { temperatureC: number; bias: number | null; samples: [number, number][] }
export interface Capture { request: SweepRequest; curves: Curve[] }
export type Draft = { [K in keyof SweepRequest]: K extends "mode" | "device" ? SweepRequest[K] : string };

export const axes = {
  diode: { x: "VAK", y: "ID" }, input: { x: "VBE", y: "IB" },
  output: { x: "VCE", y: "IC" }, transfer: { x: "VBE", y: "IC" },
};

export function preset(device: Device, mode: Mode, previous?: Draft): Draft
{
  const polarity = device === "pnp" ? "-" : "";
  const diode = device === "diode";
  const output = mode === "output";
  const defaults = {
    saturationA: diode ? "10 fA" : "100 aA", emission: "1", beta: "100", betaExponent: "0", earlyV: "0",
    temperaturesC: "0, 27, 60", points: "201",
  };
  return {
    ...defaults, ...previous, device, mode,
    startV: diode ? "-0.2" : "0",
    stopV: diode ? "0.68" : polarity + (output ? "5" : "0.78"),
    biases: diode ? "" : (output ? ["10 µA", "20 µA", "30 µA"] : ["5 V"]).map(value => polarity + value).join(", "),
  };
}

function read(text: string, unit: string, label: string)
{
  const value = parseQuantity(text, unit);
  if (value === undefined) { throw new Error("Check " + label + "."); }
  return value;
}

function series(text: string, unit: string, label: string)
{
  const values = text.split(/[,;\n]/).map(s => read(s, unit, label));
  if (values.length > 8 || new Set(values).size !== values.length)
  {
    throw new Error("Choose up to eight distinct values for " + label + ".");
  }
  return values;
}

export function requestFor(draft: Draft): SweepRequest
{
  const { device, mode } = draft;
  const points = read(draft.points, "", "sample count");
  if (!Number.isInteger(points) || points < 2 || points > 501) { throw new Error("Use 2 to 501 samples."); }
  const temperaturesC = series(draft.temperaturesC, "°C", "temperatures");
  if (temperaturesC.some(t => t < -55 || t > 150)) { throw new Error("Temperatures must be between −55 and 150 °C."); }
  return {
    device, mode, points, temperaturesC,
    startV: read(draft.startV, "V", "start voltage"), stopV: read(draft.stopV, "V", "stop voltage"),
    biases: device === "diode" ? [] : series(draft.biases, mode === "output" ? "A" : "V", "bias steps"),
    saturationA: read(draft.saturationA, "A", "saturation current"),
    emission: read(draft.emission, "", "emission coefficient"),
    beta: read(draft.beta, "", "forward gain"), betaExponent: read(draft.betaExponent, "", "gain exponent"),
    earlyV: read(draft.earlyV, "V", "Early voltage"),
  };
}

interface State
{
  draft: Draft;
  capture?: Capture;
  busy: boolean;
  error?: string;
}

/** One isolated test fixture per meter. A late reply cannot replace a newer setup. */
export class CharacteristicSession
{
  private listeners = new Set<() => void>();
  private state: State = { draft: preset("diode", "diode"), busy: false };
  snapshot = () => this.state;
  subscribe = (notify: () => void) =>
  {
    this.listeners.add(notify);
    return () => { this.listeners.delete(notify); };
  };

  private publish(state: State)
  {
    this.state = state;
    this.listeners.forEach(notify => notify());
  }

  edit(draft: Draft) { this.publish({ draft, busy: false }); }

  async measure(solve: (request: SweepRequest) => Promise<Curve[]>)
  {
    if (this.state.busy) { return; }
    const { draft } = this.state;
    const pending = { draft, busy: true };
    this.publish(pending);
    try
    {
      const request = requestFor(draft);
      const curves = await solve(request);
      if (this.state !== pending) { return; }
      if (!curves.length || curves.some(c => c.samples.length !== request.points))
      {
        throw new Error("Incomplete characteristic sweep.");
      }
      this.publish({ draft, busy: false, capture: { request, curves } });
    }
    catch (why)
    {
      if (this.state === pending) { this.publish({ draft, busy: false, error: why instanceof Error ? why.message : String(why) }); }
    }
  }
}
