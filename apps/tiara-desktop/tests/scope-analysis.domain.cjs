const test = require("node:test");
const { strict: assert } = require("node:assert");
const { measure, compare, region, defaults, ordered } = require("../src/instruments/analysis/measurements.ts");
const { track, move } = require("../src/instruments/analysis/tracking.ts");
const { Statistics, Histogram, Mask, envelope } = require("../src/instruments/analysis/accumulate.ts");
const { voltage, Gate } = require("../src/instruments/analysis/monitor.ts");
const { Session } = require("../src/instruments/analysis/session.ts");
const { find, fromTrigger, toTrigger } = require("../src/instruments/analysis/search.ts");
const { initialView } = require("../src/instruments/scopeView.ts");

function trace(values, step = 1, zero = 0) { return { values, step, zero, unit: "V" }; }
function near(a, b) { assert.ok(Math.abs(a - b) < 1e-10, a + " vs " + b); }

test("search marks level equality once and requires both ends of a qualified pulse", () =>
{
  const q = { source: 0, level: 1, slope: "either" };
  const input = trace([2, 1, 0, 1, 1, 2, 1, 0, 1, 2], 0.001);
  assert.deepEqual(find(input, q).map(x => x.index), [1, 3, 6, 8]);
  const pulse = { ...q, slope: "rising", pulse: { test: "inside", lower: 0.002, upper: 0.004 } };
  assert.deepEqual(find(input, pulse).map(x => [x.start, x.index]), [[3, 6]]);
  assert.equal(find(input, { ...pulse, slope: "falling" }).length, 0);
  assert.equal(find(input, { ...pulse, pulse: { test: "less", upper: 0.003 } }).length, 0);
  assert.equal(find(input, { ...pulse, pulse: { test: "greater", lower: 0.003 } }).length, 0);
  assert.equal(find(input, { ...pulse, pulse: { test: "greater", lower: 0.002 } }).length, 1);
  assert.equal(find(trace([2, 0, 2], 0.001), pulse).length, 0);
  const roll = { ...trace([0, 2, 0], 0.001), times: [0, 0.001, 0.007] };
  near(find(roll, pulse)[0].width, 0.0035);
});

test("search and trigger copy require a matching source type, timing and compatible conditioning", () =>
{
  const edge = { levelVolts: 1, slope: "either", source: 2, auto: false };
  const pulse = { ...edge, slope: "falling", condition: { kind: "pulse", timing: { test: "less", upper: 0.01 } } };
  const settings = fromTrigger(pulse, true);
  const copied = toTrigger(settings, pulse, 0.001);
  assert.deepEqual(copied.condition, pulse.condition);
  assert.equal(copied.auto, false);
  assert.equal(copied.slope, "falling");
  assert.equal(toTrigger(settings, edge, 0.001), undefined);
  assert.equal(toTrigger(settings, pulse, 0.1), undefined);
  assert.equal(toTrigger({ ...settings, source: 4 }, pulse, 0.001), undefined);
  assert.equal(fromTrigger(edge, true), undefined);
  assert.equal(fromTrigger({ ...edge, noiseReject: true }, false), undefined);
  assert.equal(fromTrigger({ ...edge, coupling: "ac" }, false), undefined);
  assert.equal(fromTrigger(edge, false).source, 2);
});

test("background analysis isolates devices, suppresses replays and stops the failing scope", () =>
{
  const view = initialView();
  const make = () =>
  {
    const model = new Session();
    model.items.push({ choice: { ...model.choice, key: "mean" }, stats: new Statistics() });
    model.stop = true;
    model.mask = new Mask(0, trace([0, 1, 0]), 0, 0.1, 0);
    model.mask.running = true;
    return model;
  };
  const a = make(), b = make();
  const next = (model, t, value, selected = null) => model.background({ view }).consume({
    settings: { channels: Array.from({ length: 4 }, () => ({ enabled: true })) },
    capture: { channels: [{ volts: [0, value, 0] }], stepSeconds: 1, triggerSeconds: null, startSeconds: t },
    frames: { selected },
  });
  assert.equal(next(a, 1, 1), false);
  assert.equal(next(a, 1, 1), false);
  assert.equal(next(a, 2, 9, 0), false);
  assert.equal(next(b, 1, 1), false);
  assert.equal(next(a, 3, 9), true);
  assert.equal(a.items[0].stats.result.count, 2);
  assert.equal(a.mask.failed, 1);
  a.reset();
  assert.equal(b.items[0].stats.result.count, 1);
  assert.equal(b.mask.running, true);
});

test("roll timing uses actual sample instants", () =>
{
  const input = { ...trace([0, 2, 0], 1, 1), times: [-2, 0, 1] };
  const hit = track(input, "seconds", { seconds: -1, value: 0 });
  near(hit.value, 1);
  const data = measure(input).values;
  near(data.rise, 1.6);
  near(data.fall, 0.8);
  near(data.posWidth, 1.5);
});
const trapezoid = trace([0, 0, 5, 10, 10, 5, 0, 0, 0, 0, 0, 5, 10], 0.001);

test("asymmetric train counts complete pulses and all full transitions", () =>
{
  const { values: v } = measure(trapezoid);
  near(v.period, 0.009);
  near(v.rise, 0.0016);
  near(v.fall, 0.0016);
  near(v.posWidth, 0.003);
  near(v.negWidth, 0.006);
  near(v.posDuty, 100 / 3);
  near(v.negDuty, 200 / 3);
  near(v.riseSlew, 5000);
  near(v.fallSlew, -5000);
  near(v.timeMax, 0.003);
  near(v.timeMin, 0);
  assert.deepEqual([v.posCount, v.negCount, v.rising, v.falling], [1, 1, 2, 1]);
  const partial = measure(trace([0, 1, 1, 0])).values;
  assert.equal(partial.period, undefined);
  assert.equal(partial.posDuty, undefined);
  assert.equal(partial.cycle, undefined);
  assert.equal(partial.posWidth, 2);
  const dc = measure(trace([2, 2, 2])).values;
  assert.equal(dc.frequency, undefined);
  assert.equal(dc.rise, undefined);
  assert.equal(dc.rising, 0);
  assert.equal(dc.overshoot, undefined);
  assert.equal(measure(trace([])), undefined);
});

test("plateaus ignore excursions, preshoot is signed and AC RMS excludes DC", () =>
{
  const values = trace([1, 1, 1, 0, 7, 5, 5, 5]);
  const v = measure(values).values;
  assert.deepEqual([v.top, v.base, v.amplitude, v.overshoot, v.preshoot], [5, 1, 4, 50, -25]);
  near(v.lower, 1.4);
  near(v.middle, 3);
  near(v.upper, 4.6);
  assert.equal(measure(values, { ...defaults, method: "extrema" }).values.amplitude, 7);
  const sine = trace(Array.from({ length: 256 }, (_, i) => 3 + 2 * Math.sin(i * Math.PI / 32)));
  const data = measure(sine).values;
  near(data.mean, 3);
  near(data.rms, Math.sqrt(11));
  near(data.ac, Math.SQRT2);
  near(data.cycle, Math.sqrt(11));
});

test("delay and phase pair the first complete source edges with signed wrap", () =>
{
  const a = measure(trace([0, 0, 1, 1, 0, 0, 1, 1, 0]));
  const b = measure(trace([0, 0, 0, 1, 1, 0, 0, 1, 1]));
  for (const edge of ["rising", "falling"])
  {
    assert.deepEqual(compare(a, b, edge, edge), { delay: 1, phase: 90 });
    assert.deepEqual(compare(b, a, edge, edge), { delay: -1, phase: -90 });
  }
  assert.deepEqual(compare(a, b, "rising", "falling"), { delay: 3, phase: -90 });
  assert.deepEqual(compare(a, b, "falling", "rising"), { delay: -1, phase: -90 });
  assert.deepEqual(compare(a, a, "rising", "falling"), { delay: 2, phase: -180 });
  assert.deepEqual(compare(measure(trace([0, 1])), b, "rising", "rising"), { delay: 2 });
  assert.deepEqual(compare(a, undefined, "rising", "rising"), {});
});

test("source thresholds and inclusive zoom reject bad settings and exclude a transient", () =>
{
  const config = { ...defaults, lower: 2, middle: 5, upper: 8, percent: false };
  near(measure(trapezoid, config).values.rise, 0.0012);
  assert.equal(ordered({ ...config, lower: 5 }), false);
  assert.equal(ordered({ ...defaults, upper: 101 }), false);
  assert.equal(ordered({ ...defaults, method: "manual", top: -1 }), false);
  const area = region(trace([50, 1, 2, 3, 4], 0.001, 2), [1, 3]);
  const values = measure(area).values;
  assert.equal(values.max, 3);
  near(values.timeMin, -0.001);
  near(values.timeMax, 0.001);
  const a = new Statistics(), b = new Statistics();
  [1, 2, 3].forEach(i => { a.push(i, i, 2); b.push(i, i, 5); });
  a.push(3, 8, 2);
  assert.equal(a.result.count, 2);
  near(a.result.mean, 2.5);
  near(a.result.ac, 0.5);
  a.reset(3);
  a.push(3, 4, 2);
  assert.equal(a.result, undefined);
  assert.equal(b.result.count, 3);
});

test("track both directions, choose nearest crossing or earlier tie, link a pair and retain physical time", () =>
{
  const s = trace([0, 2, 0], 1, 1);
  const tracking = { axis: "seconds", linked: true, cursors: [
    { source: 0, seconds: -0.5, value: 1 }, { source: 1, seconds: 0, value: 1 },
  ] };
  const [a, b] = tracking.cursors;
  assert.equal(track(s, "seconds", a).value, 1);
  assert.equal(track(s, "value", b).seconds, -0.5);
  move(tracking, 0, 0);
  assert.equal(b.seconds, 0.5);
  assert.equal(track(s, "value", b).seconds, 0.5);
  assert.equal(track(region(s, [1, 2]), "seconds", b).value, 1);
  tracking.axis = "value";
  move(tracking, 1, 1.5);
  assert.equal(a.value, 1.5);
  assert.equal(track(s, "value", { ...a, value: 3 }), undefined);
  assert.equal(track(s, "seconds", { ...b, seconds: 2 }), undefined);
  assert.equal(track(trace([1, 1, 1]), "value", { ...b, value: 1 }).seconds, 0.5);
});

test("DVM handles simulated bias, AC and total RMS, closed limits, missing input", () =>
{
  const data = { channels: [[3, 5, 3, 1]], atPs: [1, 2, 3, 4] };
  const c = { mode: "mean", source: 0, limits: "inside", low: 3, high: 5 };
  assert.deepEqual(voltage(data, c), { value: 3, alert: true });
  assert.equal(voltage(data, { ...c, limits: "outside", low: 1, high: 3 }).alert, false);
  near(voltage(data, { ...c, mode: "ac" }).value, Math.SQRT2);
  near(voltage(data, { ...c, mode: "rms" }).value, Math.sqrt(11));
  assert.equal(voltage(undefined, c), undefined);
  assert.equal(voltage(data, { ...c, source: 1 }), undefined);
});

test("counter gates simulated time and counts interpolated crossings spanning batches exactly once", () =>
{
  const gate = new Gate();
  const config = { source: 0, edge: "rising", digits: 3, level: 0.5 };
  const batch = (start, end, dc) =>
  {
    const indices = Array.from({ length: end - start }, (_, i) => i + start);
    return { atPs: indices.map(i => i * 1e8), channels: [indices.map(i => dc ? 1 : Number(i % 4 >= 1 && i % 4 <= 2))] };
  };
  gate.feed(batch(0, 5), config);
  gate.feed(batch(5, 11), config);
  gate.feed(batch(5, 11), config);
  assert.equal(gate.count, 3);
  near(1 / gate.period, 2500);
  gate.feed(batch(11, 21, true), config);
  assert.equal(gate.period, undefined);
  gate.reset(batch(11, 21, true));
  gate.feed(batch(11, 21, true), config);
  assert.equal(gate.count, 0);
  gate.feed(batch(21, 33, true), config);
  assert.equal(gate.period, undefined);
});

test("vertical bins include region boundaries and horizontal bins resolve sub-sample jitter", () =>
{
  const area = { direction: "vertical", low: 0, high: 2, left: 0, right: 2, bins: 2 };
  const a = new Histogram(area);
  a.push(1, trace([0, 0, 2, 8]));
  a.push(1, trace([0, 0, 2, 8]));
  assert.deepEqual(a.bins, [2, 1]);
  assert.equal(a.peak, 2);
  near(a.mean, 2 / 3);
  near(a.deviation, Math.sqrt(8 / 9));
  const b = new Histogram({ ...area, direction: "horizontal", bins: 4 });
  b.push(1, trace([0, 4]));
  b.push(2, trace([0, 4 / 3]));
  assert.deepEqual(b.bins, [1, 1, 0, 0]);
  near(b.mean, 0.5);
  const c = new Histogram({ ...area, low: 4, high: 8, bins: 8 }, 2);
  c.push(2, trace([6]));
  c.push(3, trace([1]));
  assert.equal(c.count, 0);
});

test("mask tolerances, missing frames, distinct results, retention and reset", () =>
{
  assert.deepEqual(envelope([0, 4, 0], 0.5, 0), { low: [-0, 2, -0], high: [2, 4, 2] });
  const a = new Mask(0, trace([0, 4, 0]), 0, 0.1, 0);
  a.running = true;
  a.push(0, trace([0, 4, 0]), false);
  a.push(1, trace([0.1, 4.09999, -0.1]), false);
  a.push(1, trace([0, 9, 0]), false);
  a.push(2, undefined, false);
  a.push(3, trace([0, 4]), false);
  assert.equal(a.passed, 1);
  assert.equal(a.failed, 0);
  assert.equal(a.push(4, trace([0, 4.10001, 0]), true), true);
  assert.equal(a.running, false);
  assert.equal(a.failed, 1);
  assert.equal(a.failure.values[1], 4.10001);
  a.reset(4);
  assert.equal(a.failure, undefined);
  assert.equal(a.passed + a.failed, 0);
});
