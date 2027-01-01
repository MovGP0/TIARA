const { test } = require("node:test");
const assert = require("node:assert/strict");
const { initialView, evaluate, fit } = require("../src/instruments/scopeView.ts");

const sample = (...channels) => ({ startSeconds: 0, triggerSeconds: null, stepSeconds: 0.1,
  channels: channels.map(volts => ({ volts })) });

test("math traces use physical values, enforce aligned earlier sources and preserve captures", () => {
  const scope = { capture: sample([-2, 0, 3]), stored: sample([1, 2, 3]) };
  const original = structuredClone(scope);
  const { math } = initialView();
  math.forEach(c => c.enabled = true);
  Object.assign(math[0], { invert: true, offset: 2, scale: 4 });
  math[1].source = 8;
  math[2].source = 4;
  assert.deepEqual(evaluate(scope, math).map(r => r.values), [[2, -0, -3], [2, -0, -3], [1, 2, 3], null]);
  assert.match(evaluate(scope, math)[3].error, /unavailable/);
  assert.deepEqual(scope, original);
  assert.deepEqual(fit([-1, 5]), { scale: 1, offset: -2 });
  assert.ok(fit([0, 0]).scale > 0);
  math[0].source = 9;
  scope.stored.stepSeconds /= 2;
  const invalid = evaluate(scope, math);
  assert.match(invalid[0].error, /earlier/);
  assert.match(invalid[1].error, /unavailable/);
  assert.match(invalid[2].error, /grids/);
  scope.stored.stepSeconds *= 2;
  scope.stored.triggerSeconds = 0;
  assert.match(evaluate(scope, math)[2].error, /grids/);
});

const { zoomRange } = require("../src/instruments/scopeProjection.ts");

test("zoom anchors, clamps and preserves time coordinates for a shifted trigger", () => {
  const { screen } = initialView();
  const record = sample(Array(501).fill(0));
  record.triggerSeconds = 13;
  assert.equal(zoomRange(record,screen),undefined);
  Object.assign(screen, { zoom: 5, anchor: "Trigger" });
  const interval = zoomRange(record,screen);
  assert.deepEqual(interval,[80,180]);
  assert.deepEqual(zoomRange(record,{...screen,pan:100}),[400,500]);
  assert.deepEqual(zoomRange(record,{...screen,pan:-100}),[0,100]);
  assert.deepEqual(zoomRange(record,{...screen,anchor:"Center"}),[200,300]);
  assert.deepEqual(zoomRange(record,{...screen,anchor:"Right"}),[400,500]);
});

const { readSetup, writeSetup, readReference, writeReference, snapshot, scopeCsv, referenceCsv } =
  require("../src/instruments/scopeStorage.ts");

test("named setups exclude acquired data, reject invalid controls and cannot create cycles", () => {
  const view = initialView();
  view.xy.enabled = true;
  view.math[2].source = 9;
  view.references[2] = {values:[123456789]};
  const data = writeSetup("Power rail",{secondsPerDiv:0.005},view);
  assert.ok(!data.includes("123456789"));
  const setup = readSetup(data);
  assert.equal(setup.name,"Power rail");
  assert.equal(setup.settings.secondsPerDiv,0.005);
  assert.equal(setup.view.xy.enabled,true);
  assert.deepEqual(setup.view.math,view.math);
  assert.throws(() => readSetup("bad data"));
  assert.throws(() => readSetup(data.replace('"source":9','"source":10')));
  assert.throws(() => readSetup(data.replace('"height":180','"height":-1')));
});

test("stored reference is independent and portable, bad or mismatched data is rejected", () => {
  const capture = sample([0,1,2]);
  const settings = { channels: [{voltsPerDiv:0.5,offsetVolts:-1}] };
  const ref = snapshot(capture,settings,0,"Rail");
  capture.channels[0].volts[2] = 100;
  const data = writeReference(ref);
  assert.deepEqual(readReference(data),ref);
  assert.match(referenceCsv(ref),/0.1,2/);
  assert.throws(() => readReference(data.replace('"step":0.1','"step":0')));
  assert.throws(() => readReference(data.replace('[0,1,2]','[0,null,2]')));
  const {math} = initialView();
  Object.assign(math[0],{enabled:true,source:12});
  assert.deepEqual(evaluate({capture},math,[ref])[0].values,[0,1,2]);
  assert.match(evaluate({capture},math,[{...ref,shift:1}])[0].error,/grid/);
});

test("screen and memory CSV retain original time, metadata and visibility", () => {
  const capture = sample([0,1,2,3], [4,5,6,7]);
  const settings = { secondsPerDiv:0.02,positionDiv:0,channels:[{label:'A,"1"',enabled:true},{enabled:false,unit:"A"}] };
  assert.equal(scopeCsv(capture,settings,true,[1,2]), 'Time (s),"CH1 A,""1"" (V)"\r\n0.1,1\r\n0.2,2\r\n');
  const memory = scopeCsv(capture,settings,false);
  assert.ok(memory.includes('"CH2 (A)"'));
  assert.equal(memory.trim().split("\n").length,5);
});
