import { expect, test } from "@playwright/test";
import { Recording } from "../src/instruments/recording";
import { sine } from "./fixtures/generator";
import { defaultBurst, defaultCoupling, defaultModulation, defaultSum, defaultSweep, type Generator, type Waveform } from "../src/instruments/generatorTypes";

test("generator logs the active clock, asymmetric edges and loaded levels per channel", () =>
{
  const log = new Recording();
  const wave: Waveform = {
    shape: "arbitrary", mode: "continuous", frequencyHz: 750, amplitudeVpp: 2, offsetVolts: 0, phaseDegrees: 0,
    dutyPercent: 25, loadOhms: 50, sampleRateHz: 16000, samples: [0, 0.5, 1, 0.5, 0, -0.5, -1, -0.5],
    stopHz: 2000, sweepSeconds: 1, burstCycles: 1, burstPeriodSeconds: 0.01,
  };
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [wave, { ...wave, shape: "noise", noiseSeed: 47 }] },
    enabled: [true, true], preview: [preview, preview], rmsVolts: [0.5, null], dbm: [10 * Math.log10(5), null],
  };
  const record = () => log.append({ state: "live", frames: [], measurements: [], ended: false,
    device: { instance: "1", channels: [], generator } });
  record();
  expect(log.csv()).toContain(",1,16000,set_Sa/s");
  expect(log.csv()).toContain(",1,2000,set_Hz");
  expect(log.csv()).not.toContain("750,set_Hz");
  expect(log.csv()).toContain(",1,0.5,set_Vrms");
  expect(log.csv()).toContain(",1," + (10 * Math.log10(5)) + ",set_dBm");
  expect(log.csv()).toContain(",2,47,seed");
  log.clear();
  generator.enabled[1] = false;
  generator.settings.channels[0] = { ...wave, shape: "pulse", frequencyHz: 1000, riseSeconds: 0.00001, fallSeconds: 0.00002 };
  record();
  expect(log.csv()).toContain(",1,0.00025,width_s");
  expect(log.csv()).toContain(",1,0.00001,rise_s");
  expect(log.csv()).toContain(",1,0.00002,fall_s");
  expect(log.csv()).not.toContain("set_Sa/s");
  expect(log.csv()).not.toContain("seed");
});

test("generator records only the active modulation and sum parameters on each output", () =>
{
  const log = new Recording();
  const first = sine(1);
  first.mode = "modulation";
  first.modulation = { ...defaultModulation, kind: "fsk", hopHz: 2400, inverted: true,
    source: "external", externalRateHz: 600, bits: [false, true, true] };
  const second = sine(2);
  second.sum = { ...defaultSum, enabled: true, source: "ramp", frequencyHz: 800, ratioPercent: 35 };
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [first, second] }, enabled: [true, true], preview: [preview, preview],
  };
  const record = () => log.append({ state: "live", frames: [], measurements: [], ended: false,
    device: { instance: "1", channels: [], generator } });
  record();
  expect(log.csv()).toContain(",1,600,fsk_external_Sa/s");
  expect(log.csv()).toContain(",1,2400,hop_Hz");
  expect(log.csv()).toContain(",1,1,inverted");
  expect(log.csv()).toContain(",2,800,sum_ramp_Hz");
  expect(log.csv()).toContain(",2,35,sum_%");
  expect(log.csv()).not.toContain("depth_%");
  log.clear();
  first.modulation = { ...defaultModulation, rateHz: 50, depthPercent: 60, suppressed: true };
  second.sum.enabled = false;
  record();
  expect(log.csv()).toContain(",1,50,am_Hz");
  expect(log.csv()).toContain(",1,60,dsb_sc_%");
  expect(log.csv()).not.toMatch(/inverted|hop_Hz|sum_|external_Sa/);
  log.clear();
  first.mode = "continuous";
  record();
  expect(log.csv()).not.toMatch(/am_Hz|dsb_sc/);
});

test("generator logs live sweep and gate state per clock tick and omits inactive controls", () =>
{
  const log = new Recording();
  const a = sine(1);
  a.mode = "sweep";
  a.sweep = { ...defaultSweep, trigger: "manual", kind: "step", points: 3, startHoldSeconds: 0.125, markerHz: 1500 };
  const b = sine(2);
  b.mode = "burst";
  b.burst = { ...defaultBurst, trigger: "external", kind: "gated", falling: true, idle: "point", idlePoint: 4096 };
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [a, b] }, enabled: [true, true], preview: [preview, preview],
    timing: [
      { state: "running", frequencyHz: 1500, externalHigh: false, markerHigh: false, markerSeconds: 0.5 },
      { state: "finishing", frequencyHz: 1000, externalHigh: true, markerHigh: false, markerSeconds: null },
    ],
  };
  const record = () => log.append({ state: "live", frames: [], measurements: [], ended: false, lastPs: 1000000000000,
    device: { instance: "1", channels: [], generator } });
  record();
  const csv = log.csv();
  expect(csv).toContain(",ps,1000000000000,1,1500,instant_Hz");
  expect(csv).toContain(",1,manual,trigger");
  expect(csv).toContain(",1,3,points");
  expect(csv).toContain(",1,0.125,start_hold_s");
  expect(csv).toContain(",1,0.5,marker_s");
  expect(csv).toContain(",1,0,marker_high");
  expect(csv).toContain(",2,finishing,state");
  expect(csv).toContain(",2,1,active_low");
  expect(csv).toContain(",2,1,external_high");
  expect(csv).toContain(",2,4096,idle_point");
  expect(csv).not.toMatch(/delay_s|burst_period_s|cycles|falling_edge/);
  log.clear();
  generator.enabled[0] = false;
  delete generator.timing;
  delete b.burst;
  record();
  expect(log.csv()).toContain(",2,finite,burst");
  expect(log.csv()).toContain(",2," + b.burstCycles + ",cycles");
  expect(log.csv()).toContain(",2," + b.burstPeriodSeconds + ",burst_period_s");
  expect(log.csv()).not.toMatch(/sweep|marker|active_low|idle_point|state|instant_Hz/);
});

test("generator logs only active channel relations and the signed follower offset", () =>
{
  const log = new Recording();
  const first = { ...sine(1), offsetVolts: 0.25, phaseDegrees: 10 };
  const second = { ...sine(2), frequencyHz: 2000, phaseDegrees: -20 };
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [first, second], coupling: {
      ...defaultCoupling,
      frequency: { enabled: true, kind: "ratio", value: 2 },
      phase: { enabled: true, kind: "deviation", value: -30 },
    } },
    enabled: [true, true], preview: [preview, preview],
  };
  const record = () => log.append({ state: "live", frames: [], measurements: [], ended: false, lastPs: 10000,
    device: { instance: "1", channels: [], generator } });
  record();
  const coupled = log.csv();
  expect(coupled).toContain(",ps,10000,1,2,frequency_ratio");
  expect(coupled).toContain(",2,2000,set_Hz");
  expect(coupled).toContain(",2,-30,phase_deviation_deg");
  expect(coupled).toContain(",2,-20,set_deg");
  expect(coupled).not.toMatch(/amplitude_deviation|track/);
  log.clear();
  generator.settings = { channels: [first, first], track: "invert" };
  record();
  const tracked = log.csv();
  expect(tracked).toContain(",1,1,track_sign");
  expect(tracked).toContain(",2,invert,track");
  expect(tracked).toContain(",2,-1,track_sign");
  expect(tracked).toContain(",2,-0.25,offset_V");
  expect(tracked).not.toMatch(/frequency_ratio|phase_deviation/);
  log.clear();
  first.shape = "dc";
  generator.enabled[0] = false;
  record();
  expect(log.csv()).toContain(",2,-0.25,set_V");
  expect(log.csv()).not.toContain(",1,1,track_sign");
});

test("counter CSV logs a held observation once at its gate time with both outputs off", () =>
{
  const log = new Recording();
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [sine(1), sine(2)] }, enabled: [false, false], preview: [preview, preview],
    counter: { connected: true, gateSeconds: 0.001, atPs: 1000000000, state: "stop", statistics: null,
      reading: { frequencyHz: 4000, periodSeconds: 0.00025, dutyPercent: 25, positiveSeconds: 0.0000625, negativeSeconds: 0.0001875 } },
  };
  const record = (instance: string) => log.append({ state: "live", frames: [], measurements: [], ended: false,
    device: { instance, channels: [], generator } });
  expect(record("1")).toBe(true);
  expect(record("1")).toBe(false);
  expect(log.length).toBe(5);
  for (const pair of ["4000,Hz", "0.00025,period_s", "25,duty_%", "0.0000625,positive_s", "0.0001875,negative_s"])
  {
    expect(log.csv()).toContain(",ps,1000000000,3," + pair);
  }
  expect(record("2")).toBe(true);
  log.clear();
  expect(record("2")).toBe(true);
  generator.counter!.reading = null;
  expect(record("2")).toBe(false);
});

test("CSV reports routed sync settings independently and omits unavailable connectors", () =>
{
  const log = new Recording();
  const preview = { volts: [], durationSeconds: 0.001, clipped: false };
  const generator: Generator = {
    settings: { channels: [sine(1), sine(2)], syncOutputs: [
      { enabled: true, inverted: true, delaySeconds: 0.000025 },
      { enabled: false, inverted: true, delaySeconds: 0 },
    ] },
    enabled: [true, true], preview: [preview, preview], syncConnected: [true, true],
    syncAvailable: [true, true], syncDelayAllowed: [true, true],
  };
  const record = () => log.append({ state: "live", frames: [], measurements: [], ended: false, lastPs: 1000,
    device: { instance: "1", channels: [], generator } });
  record();
  expect(log.csv()).toContain(",ps,1000,1,1,sync_enabled");
  expect(log.csv()).toContain(",ps,1000,1,1,sync_inverted");
  expect(log.csv()).toContain(",ps,1000,1,0.000025,sync_delay_s");
  expect(log.csv()).toContain(",ps,1000,2,0,sync_enabled");
  expect(log.csv()).not.toContain(",ps,1000,2,1,sync_inverted");
  log.clear();
  generator.syncConnected = [false, true];
  generator.syncAvailable = [true, false];
  record();
  expect(log.csv()).not.toContain("sync_");
});
