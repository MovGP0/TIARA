const { test } = require("node:test");
const assert = require("node:assert/strict");
const { initialView, evaluate, fit, xyPath } = require("../src/instruments/scopeView.ts");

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

test("in-phase and quadrature XY use simultaneous samples, scales and Z blanking", () => {
  const record = sample([0, 1, 0, -1], [1, 0, -1, 0], [1, 0, -1, 1]);
  const { xy } = initialView();
  const channels = [{ voltsPerDiv: 1, offsetVolts: 0 }, { voltsPerDiv: 2, offsetVolts: 1 }];
  assert.equal(xyPath(record, xy, channels), "M500.00,300.00L600.00,350.00L500.00,400.00L400.00,350.00");
  assert.equal(xyPath(record, { ...xy, y: 0 }, channels), "M500.00,400.00L600.00,300.00L500.00,400.00L400.00,500.00");
  assert.equal(xyPath(record, { ...xy, z: 2 }, channels), "M500.00,300.00M400.00,350.00");
  assert.equal(xyPath(record, { ...xy, z: 3 }, channels), null);
});

const { pixels, zoomRange, zoomSettings, remember } = require("../src/instruments/scopeProjection.ts");
const { sampleX } = require("../src/instruments/scopeView.ts");

test("zoom anchors, clamps and preserves time coordinates for a shifted trigger", () => {
  const { screen } = initialView();
  const record = sample(Array(501).fill(0));
  record.triggerSeconds = 13;
  assert.equal(zoomRange(record,screen),undefined);
  Object.assign(screen, { zoom: 5, anchor: "Trigger" });
  const interval = zoomRange(record,screen);
  assert.deepEqual(interval,[80,180]);
  const x = sampleX(record,zoomSettings(record,{},interval));
  assert.equal(x(80),0);
  assert.equal(x(180),1000);
  assert.deepEqual(zoomRange(record,{...screen,pan:100}),[400,500]);
  assert.deepEqual(zoomRange(record,{...screen,pan:-100}),[0,100]);
  assert.deepEqual(zoomRange(record,{...screen,anchor:"Center"}),[200,300]);
  assert.deepEqual(zoomRange(record,{...screen,anchor:"Right"}),[400,500]);
});

test("dense display keeps spikes and roll displays measured timestamps", () => {
  const values = Array(32768).fill(0);
  values[8] = 4;
  values[10] = -3;
  const drawn = pixels(values,i => i/33);
  assert.ok(drawn.includes(8) && drawn.includes(10));
  assert.ok(drawn.length < 4000);
  const x = sampleX({...sample([1,2,3]),timesSeconds:[0,0.2,1]}, { secondsPerDiv:0.1 });
  assert.deepEqual([x(0),x(1),x(2)],[0,200,1000]);
});

test("persistence uses simulation timestamps, holds on redraw, resets on rescale and bounds history", () => {
  const { trails } = require("../src/instruments/scopeProjection.ts");
  const h = {};
  for (const t of [0,1,1,2]) remember(h,"A",t,[[9,9]],2);
  assert.equal(h.hits[9],3);
  assert.equal(trails(h,4,2).size,0);
  remember(h,"B",3,[[8]],-1);
  assert.equal(h.hits[9],0);
  const buffer = h.hits;
  for (let t=4;t<510;t++) remember(h,"B",t,[[9]],-1);
  assert.equal(h.hits,buffer);
  assert.equal(h.hits[9],255);
  assert.equal(h.hits[8],1);
  assert.equal(trails(h,510,-1).size,2);
  remember(h,"B",1,[[9]],-1);
  assert.equal(h.hits[8],0);
  remember(h,"B",1,[],0);
  assert.equal(h.hits,undefined);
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
