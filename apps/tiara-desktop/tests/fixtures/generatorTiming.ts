import type { Generator, GeneratorEvent, Preview, Timing, Waveform } from "../../src/instruments/generatorTypes";

// Static replies for the placed generator. The browser tests exercise the
// controls and the plots. Native tests own the advancing circuit clock.
function markerSeconds(w: Waveform)
{
  const s = w.sweep;
  if (w.mode !== "sweep" || !s) { return null; }
  const span = w.stopHz - w.frequencyHz;
  const marker = s.markerHz ?? (w.frequencyHz + w.stopHz) / 2;
  const fraction = span === 0 ? 0.5 : (marker - w.frequencyHz) / span;
  const at = s.kind === "step" ? Math.round((s.points - 1) * fraction) / s.points :
    s.kind === "log" && span !== 0 ? Math.log(marker / w.frequencyHz) / Math.log(w.stopHz / w.frequencyHz) : fraction;
  return s.startHoldSeconds + w.sweepSeconds * at;
}

export function armed(w: Waveform, enabled: boolean, triggered = false): Timing
{
  const sweep = w.mode === "sweep";
  const burst = w.mode === "burst" ? w.burst : undefined;
  const gated = burst?.kind === "gated";
  const source = sweep ? w.sweep?.trigger : burst?.trigger;
  const active = triggered || (gated ? burst.falling : !source || source === "internal");
  const state = !enabled ? "off" : !active ? "waiting" : burst?.delaySeconds ? "delay" : "running";
  const marker = markerSeconds(w);
  return { state, externalHigh: false, markerSeconds: marker, markerHigh: state === "running" && !!marker,
    frequencyHz: enabled && (sweep || state === "running") && w.shape !== "noise" ? w.frequencyHz : null };
}

export function triggerEvent(generator: Generator, event: GeneratorEvent)
{
  const manual = "trigger" in event;
  const channel = (manual ? event.trigger : event.external).channel;
  const tracked = generator.settings.track && generator.settings.track !== "off";
  if (tracked && channel !== 1) { throw new Error("Track triggers use the CH1 controls"); }
  const i = tracked && !generator.enabled[0] ? 1 : channel - 1;
  const timing = generator.timing![i];
  const w = generator.settings.channels[i];
  const settings = w.mode === "sweep" ? w.sweep : w.mode === "burst" ? w.burst : undefined;
  if (!generator.enabled[i] || settings?.trigger !== (manual ? "manual" : "external"))
  { throw new Error("Unarmed trigger source"); }
  if (manual)
  {
    if (timing.state !== "waiting") { throw new Error("Trigger is busy"); }
    generator.timing![i] = armed(w, true, true);
    return;
  }
  const high = event.external.high;
  if (timing.externalHigh === high) { return; }
  timing.externalHigh = high;
  if (high !== settings.falling && (timing.state === "waiting" || timing.state === "finishing"))
  { Object.assign(timing, armed(w, true, true), { externalHigh: high }); }
  else if (settings.kind === "gated" && high === settings.falling && timing.state === "running")
  { timing.state = w.shape === "noise" ? "waiting" : "finishing"; }
}

// Integrate the programmed frequencies to plot the synthetic sine examples.
function sweepTurns(w: Waveform, time: number)
{
  const s = w.sweep!;
  const from = w.frequencyHz;
  const to = w.stopHz;
  const span = to - from;
  const t = Math.max(0, Math.min(time - s.startHoldSeconds, w.sweepSeconds));
  let turns = Math.min(time, s.startHoldSeconds) * from;
  if (s.kind === "step")
  {
    const dwell = w.sweepSeconds / s.points;
    const steps = Math.min(Math.floor(t / dwell), s.points - 1);
    const delta = span / (s.points - 1);
    turns += from * t + delta * steps * (t - dwell * (steps + 1) / 2);
  }
  else if (s.kind === "log" && span !== 0)
  {
    const k = Math.log(to / from) / w.sweepSeconds;
    turns += from * Math.expm1(k * t) / k;
  }
  else { turns += t * (from + span * t / (2 * w.sweepSeconds)); }
  const after = Math.max(0, time - s.startHoldSeconds - w.sweepSeconds);
  const back = Math.max(0, after - s.stopHoldSeconds);
  return turns + after * to - (s.returnSeconds ? span * back ** 2 / (2 * s.returnSeconds) : 0);
}

export function timingPreview(w: Waveform, nominal: Preview): Preview
{
  if (w.shape !== "sine") { return nominal; }
  const sine = (cycles: number) => w.offsetVolts + w.amplitudeVpp * Math.sin(2 * Math.PI * (cycles + w.phaseDegrees / 360)) / 2;
  if (w.mode === "sweep" && w.sweep)
  {
    const s = w.sweep;
    const durationSeconds = Math.min(4 / Math.max(w.frequencyHz, w.stopHz),
      s.startHoldSeconds + w.sweepSeconds + s.stopHoldSeconds + s.returnSeconds);
    const volts = Array.from({ length: 257 }, (_, i) => sine(sweepTurns(w, durationSeconds * i / 256)));
    return { volts, durationSeconds, clipped: false };
  }
  if (w.mode !== "burst" || !w.burst) { return nominal; }
  const b = w.burst;
  const idle = b.idle === "first" ? sine(0) : b.idle === "point" ? sine(b.idlePoint / 16384) :
    w.offsetVolts + w.amplitudeVpp * (b.idle === "top" ? 0.5 : b.idle === "bottom" ? -0.5 : 0);
  const duration = Math.min(4 / w.frequencyHz, b.trigger === "internal" ? w.burstPeriodSeconds : Infinity);
  const timesSeconds = Array.from({ length: 257 }, (_, i) => b.delaySeconds + duration * i / 256);
  const volts = timesSeconds.map((_, i) =>
  {
    const cycles = w.frequencyHz * duration * i / 256;
    return b.kind === "finite" && cycles >= w.burstCycles ? idle : sine(cycles);
  });
  // Show both sides of the discontinuity at the last complete cycle.
  const stop = b.delaySeconds + w.burstCycles / w.frequencyHz;
  if (b.kind === "finite" && stop < b.delaySeconds + duration)
  {
    const at = timesSeconds.findIndex(time => time >= stop);
    timesSeconds.splice(at, 0, stop, stop);
    volts.splice(at, 0, sine(0), idle);
  }
  if (b.delaySeconds)
  {
    timesSeconds.unshift(0, b.delaySeconds);
    volts.unshift(idle, idle);
  }
  return { volts, durationSeconds: b.delaySeconds + duration, timesSeconds, clipped: false };
}
