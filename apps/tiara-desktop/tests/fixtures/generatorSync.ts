import type { Generator, GeneratorControl, SyncOutput, Waveform } from "../../src/instruments/generatorTypes";

function supportsSync(wave: Waveform)
{
  if (wave.shape === "dc" || wave.shape === "noise") { return false; }
  if (wave.mode === "modulation") { return wave.modulation?.source !== "external"; }
  if (wave.mode === "sweep") { return wave.sweep?.trigger !== "external"; }
  if (wave.mode === "burst") { return wave.burst?.trigger !== "external" && wave.burst?.kind !== "gated"; }
  return true;
}

type Command = Extract<GeneratorControl, { syncOutput: unknown }>["syncOutput"];

// Simulate the native status flags and acknowledgement, leaving the original
// requests intact for assertions. Rust tests check electrical behavior.
export function syncStatus(panel: Generator, channels?: { number: number }[])
{
  if (channels)
  { panel.syncConnected = [channels.some(c => c.number === 4), channels.some(c => c.number === 5)]; }
  const [a, b] = panel.settings.channels;
  panel.syncAvailable = [supportsSync(a), supportsSync(b) && panel.counter?.state === "off"];
  panel.syncDelayAllowed = [a.mode === "continuous" && supportsSync(a), b.mode === "continuous" && supportsSync(b)];
  if (!panel.settings.syncOutputs) { return; }
  const outputs = structuredClone(panel.settings.syncOutputs);
  for (const [i, wave] of panel.settings.channels.entries())
  {
    const period = wave.shape === "arbitrary" && wave.sampleRateHz ? wave.samples.length / wave.sampleRateHz : 1 / wave.frequencyHz;
    if (!panel.syncDelayAllowed[i] || outputs[i].delaySeconds > period)
    { outputs[i].delaySeconds = 0; }
  }
  panel.settings = { ...panel.settings, syncOutputs: outputs };
}

export function syncChange(panel: Generator, { channel, output }: Command)
{
  const fresh = (): SyncOutput => ({ enabled: true, inverted: false, delaySeconds: 0 });
  const outputs: [SyncOutput, SyncOutput] = panel.settings.syncOutputs ? structuredClone(panel.settings.syncOutputs) : [fresh(), fresh()];
  outputs[channel - 1] = output;
  panel.settings = { ...panel.settings, syncOutputs: outputs };
}
