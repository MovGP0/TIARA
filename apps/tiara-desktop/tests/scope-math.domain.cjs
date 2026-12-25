const { test } = require("node:test");
const assert = require("node:assert/strict");
const { initialView, evaluate } = require("../src/instruments/scopeView.ts");
const { spectrum, windows, filtered } = require("../src/instruments/scopeSpectrum.ts");
const near = (a, b, tol = 1e-8) => assert.ok(Math.abs(a - b) < tol, a + " != " + b);
const tone = (n, k, scale = 1) => Array.from({length: n}, (_, i) => scale * Math.sin(2 * Math.PI * k * i / n));

function run(operation, a, b, options = {}, stepSeconds = 1)
{
  const c = { stepSeconds, startSeconds: 0, triggerSeconds: null,
    channels: [{volts:a}, b ? {volts:b} : null] };
  return evaluate({ capture: c }, [{ ...initialView().math[0], enabled: true, operation, ...options }])[0];
}

test("binary operations with reversed sources, zero, missing and overflow", () => {
  const a = tone(10, 1).map(v => 2 + v), b = tone(10, 1);
  run("A − B", a, b).values.forEach(v => near(v, 2));
  run("A − B", a, b, {source:1, other:0}).values.forEach(v => near(v, -2));
  run("A + B", a, b).values.forEach((v,i) => near(v, 2 + 2*b[i]));
  assert.equal(run("A ÷ B", a, b).values[0], 0);
  assert.equal(run("A ÷ B", a, b).unit, "1");
  assert.deepEqual(run("A × B", [2,-2], [-3,4]).values, [-6,-8]);
  assert.match(run("A × B", [1e280], [1e280]).error, /Undefined/);
  assert.equal(run("A + B", a).values, null);
});

test("strict thresholds, independent sources and four-state truth table inputs", () => {
  const a = [1,1,2,2], b = [-2,1,-2,1];
  for (const [op, bits] of Object.entries({AND:"0001",OR:"0111",XOR:"0110",NOT:"1100"}))
  {
    assert.equal(run(op,a,b,{thresholdA:1, thresholdB:-2}).values.join(""), bits);
  }
  assert.equal(run("AND",a).values,null);
});

test("unary domains, coefficients, clipping of nonfinite results and integral gaps", () => {
  assert.deepEqual(run("AX + B", [-1,0,1], null, {a:2,b:-3}).values,[-5,-3,-1]);
  assert.deepEqual(run("Absolute", [-3,0,2]).values,[3,0,2]);
  assert.deepEqual(run("√A", [-1,0,4]).values,[NaN,0,2]);
  assert.deepEqual(run("log10", [0,1,100]).values,[NaN,0,2]);
  assert.deepEqual(run("ln", [-1,Math.E]).values,[NaN,1]);
  assert.deepEqual(run("exp", [0,1000]).values,[1,NaN]);
  assert.deepEqual(run("10^A", [-1,0,2]).values,[0.1,1,100]);
  assert.deepEqual(run("Integral", [2,2,NaN,3,3], null, {integralOffset:5},0.5).values,[5,6,NaN,5,6.5]);
});

test("trapezoid integration, central and endpoint derivatives use sample intervals", () => {
  assert.deepEqual(run("Integral",[0,1,2], null, {},0.5).values,[0,0.25,1]);
  assert.deepEqual(run("Derivative",[0,1,2],null,{smoothing:2},0.5).values,[2,2,2]);
  assert.deepEqual(run("Derivative",[1,1,1]).values,[0,0,0]);
  for (const n of [100, 400])
  {
    const d = run("Derivative", tone(n,1), null, {},1/n);
    assert.equal(d.unit,"V/s");
    near(d.values[n/2], -2*Math.PI,0.005);
  }
});

test("ideal filters preserve only requested bands on odd and even records", () => {
  for (const n of [501, 512])
  {
    const a = tone(n,5), b = tone(n,25), c = tone(n,55);
    const input = Object.freeze(a.map((x,i) => x + b[i] + c[i] + 2));
    for (const [kind, mask] of [["Low-pass",[2,1,0,0]], ["High-pass",[0,0,1,1]],
      ["Band-pass",[0,0,1,0]], ["Band-stop",[2,1,0,1]]])
    {
      filtered(input,1/n,kind,10,40).forEach((v,i) => near(v, mask[0]+a[i]*mask[1]+b[i]*mask[2]+c[i]*mask[3]));
    }
    assert.throws(() => filtered(input,1/20,"Low-pass",10,40));
    assert.throws(() => filtered(input,1/n,"Band-pass",40,10));
  }
});

test("one-sided FFT calibrates true frequency, window gain, DC and Nyquist", () => {
  for (const n of [501,512])
  {
    for (const name of windows)
    {
      const {amplitudes, spacing} = spectrum(tone(n,50,2),1/(n*3),name);
      near(spacing,3);
      near(amplitudes[50],2,0.0002);
      near(spectrum(Array(n).fill(3),1/n,name).amplitudes[0],3);
    }
    const off = tone(n, 12.5);
    assert.ok(spectrum(off,1/n,"Hanning").amplitudes[22] < spectrum(off,1/n,"Rectangular").amplitudes[22]/10);
  }
  near(spectrum([1,-1,1,-1],1,"Rectangular").amplitudes[2],1);
  assert.match(run("FFT",tone(32,3), null, {start:2}).error,/range/);
});

test("peak count, thresholds, excursion, plateau and frequency ranking", () => {
  const { findPeaks } = require("../src/instruments/scopeSpectrum.ts");
  const opts = { count: 2, threshold: 0.2, excursion: 0.1, order:"amplitude" };
  const peaks = [0,1,1,0.8,2,0,0.15,0];
  assert.deepEqual(findPeaks(peaks, opts),[4,1]);
  assert.deepEqual(findPeaks(peaks, {...opts,order:"frequency"}),[1,4]);
  assert.deepEqual(findPeaks(peaks, {...opts,excursion:0.3}),[4]);
  const a = tone(501,21,2), b = tone(501,23), c = tone(501,100,0.1);
  const bins = spectrum(a.map((x,i) => x+b[i]+c[i]),1/501,"Rectangular").amplitudes;
  assert.deepEqual(findPeaks(bins,opts),[21,23]);
  assert.deepEqual(findPeaks(bins,{...opts,count:1}),[21]);
});
