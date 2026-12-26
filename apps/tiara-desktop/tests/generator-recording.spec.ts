import { expect, test } from "@playwright/test";
import { Recording } from "../src/instruments/recording";
import type { Generator, Waveform } from "../src/instruments/generatorTypes";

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
