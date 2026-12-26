import type { Preview, Waveform } from "../../src/instruments/generatorTypes";

const turn = 2 * Math.PI;
type Modulation = NonNullable<Waveform["modulation"]>;

function table(samples: number[], cycles: number)
{
  const x = cycles % 1 * samples.length;
  const i = Math.floor(x);
  return samples[i] + (x - i) * (samples[(i + 1) % samples.length] - samples[i]);
}

function analog(m: Modulation, samples: number[], time: number)
{
  if (m.source === "external") { return m.externalVolts[Math.floor(time * m.externalRateHz) % m.externalVolts.length] / 5; }
  const position = time * m.rateHz % 1;
  switch (m.waveform)
  {
    case "sine": return Math.sin(turn * position);
    case "square": return position < 0.5 ? 1 : -1;
    case "triangle": return 1 - 4 * Math.abs(position - 0.5);
    case "upRamp": return 2 * position - 1;
    case "downRamp": return 1 - 2 * position;
    case "arbitrary": return table(samples, position);
    default: throw new Error("Missing modulation preview fixture");
  }
}

function pulses(w: Waveform, m: Modulation, durationSeconds: number): Preview
{
  const timesSeconds: number[] = [];
  const volts: number[] = [];
  for (let i = 0; i / w.frequencyHz < durationSeconds; i++)
  {
    const start = i / w.frequencyHz;
    const width = w.dutyPercent / 100 / w.frequencyHz + m.widthDeviationSeconds * analog(m, w.samples, start);
    const rise = 1.25 * w.riseSeconds!;
    const fall = 1.25 * w.fallSeconds!;
    const end = start + width + (rise - fall) / 2;
    timesSeconds.push(start, start + rise, end, end + fall);
    volts.push(...[-1, 1, 1, -1].map(v => w.offsetVolts + w.amplitudeVpp * v / 2));
  }
  timesSeconds.push(durationSeconds);
  volts.push(volts[0]);
  return { volts, durationSeconds, timesSeconds, clipped: false };
}

// The fixture only synthesizes the examples used by these browser tests.
// Native solver tests independently exercise actual terminal voltages.
export function modulationPreview(w: Waveform): Preview
{
  const m = w.modulation!;
  const sum = w.sum!;
  const hz = w.frequencyHz;
  const keyed = ["ask", "fsk", "psk"].includes(m.kind);
  const rate = m.source === "internal" ? m.rateHz : m.externalRateHz / (keyed ? m.bits : m.externalVolts).length;
  const durationSeconds = sum.enabled ? Math.min(2 / hz, 64 / sum.frequencyHz) : Math.max(2 / hz, Math.min(16 / hz, 2 / rate));
  if (w.shape === "pulse" && w.mode === "modulation") { return pulses(w, m, durationSeconds); }

  function sample(t: number)
  {
    const base = hz * t;
    const amplitude = w.amplitudeVpp;
    const sine = (cycles: number) => Math.sin(turn * cycles);
    if (sum.enabled)
    {
      const cycles = t * sum.frequencyHz;
      const extra = sum.source === "arbitrary" ? table(w.samples, cycles) : sine(cycles);
      return amplitude * (sine(base) + sum.ratioPercent / 100 * extra);
    }
    const key = t * m.rateHz;
    const high = (m.source === "internal" ? key % 1 >= 0.5 :
      m.bits[Math.floor(t * m.externalRateHz) % m.bits.length]) !== m.inverted;
    switch (m.kind)
    {
      case "am": {
        const modulation = m.depthPercent / 100 * analog(m, w.samples, t);
        return amplitude * sine(base) * (m.suppressed ? modulation : (1 + modulation) / 2);
      }
      case "fm": {
        const integral = (1 - Math.cos(turn * key)) / (turn * m.rateHz);
        return amplitude * sine(base + m.deviationHz * integral);
      }
      case "pm": return amplitude * sine(base + m.deviationDegrees / 360 * analog(m, w.samples, t));
      case "ask": return sine(base) * (high ? Math.max(amplitude, m.alternateVpp) : Math.min(amplitude, m.alternateVpp));
      case "fsk": {
        const highTime = (Math.floor(key) / 2 + Math.max(0, key % 1 - 0.5)) / m.rateHz;
        return amplitude * sine(base + (m.hopHz - hz) * highTime);
      }
      case "psk": return amplitude * sine(base + (high ? m.alternateDegrees / 360 : 0));
      default: throw new Error("Unsupported fixture carrier");
    }
  }

  let clipped = false;
  const limit = 10 / (w.loadOhms ? 1 + 50 / w.loadOhms : 1);
  const volts = Array.from({ length: 1025 }, (_, i) =>
  {
    const value = w.offsetVolts + sample(i * durationSeconds / 1024) / 2;
    if (Math.abs(value) > limit) { clipped = true; }
    return Math.max(-limit, Math.min(limit, value));
  });
  return { volts, durationSeconds, clipped };
}
