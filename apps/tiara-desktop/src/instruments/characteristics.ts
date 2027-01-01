import { characteristic_axes, characteristic_preset, characteristic_request, validate_characteristic } from "../wasm.ts";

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

export const axes: Record<Mode, { x: string; y: string }> = JSON.parse(characteristic_axes());

export function preset(device: Device, mode: Mode, previous?: Draft): Draft {
  return JSON.parse(characteristic_preset(device, mode, JSON.stringify(previous)));
}

export function requestFor(draft: Draft): SweepRequest {
  return JSON.parse(characteristic_request(JSON.stringify(draft)));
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
      validate_characteristic(request.points, Uint32Array.from(curves, curve => curve.samples.length));
      this.publish({ draft, busy: false, capture: { request, curves } });
    }
    catch (why)
    {
      if (this.state === pending) { this.publish({ draft, busy: false, error: why instanceof Error ? why.message : String(why) }); }
    }
  }
}
