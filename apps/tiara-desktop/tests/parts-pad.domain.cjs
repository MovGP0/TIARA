const assert = require("node:assert/strict");
const { test } = require("node:test");
const { padGeometry } = require("../src/parts/padGeometry.ts");
const { copperContours, padView, belongs, faceLayer } = require("../src/parts/footprintDrawing.ts");
const project = options => padGeometry([pad(options)]);

const pad = (o) => ({ number: '1', kind: 'smd', shape: 'rect', position_mm: [0, 0], angle: 0, size_mm: [1, 1],
  drill_mm: null, layers: ['F.Cu'], corner_radius_mm: 0, offset_mm: [0, 0], ...o });
const tris = (g) => g.surfaces.flatMap((s) => s.triangles.map((t) => t.map((i) => s.positions[i])));
const a2 = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
const hit = (ts, p) => ts.some(([a, b, c]) => { const s = a2(a, b, c);
  return Math.abs(s) > 1e-12 && a2(a, b, p) * s >= 0 && a2(b, c, p) * s >= 0 && a2(c, a, p) * s >= 0; });
const poly = (r) => 16 * r * r * Math.sin(Math.PI / 16);           // 32-gon area
const stadium = (w, h) => (w - h) * h + poly(h / 2);               // w >= h
const sampledArea = (ts, [x0, y0, x1, y1], d = 0.02) => { let n = 0;
  for (let x = x0 + d / 2; x < x1; x += d) for (let y = y0 + d / 2; y < y1; y += d) n += hit(ts, [x, y]);
  return n * d * d; };
// local footprint (u, v), y down, about centre c, rotated deg CCW in world
const world = ([cx, cy], deg, [u, v]) => { const r = (deg * Math.PI) / 180, w = -v;
  return [cx + u * Math.cos(r) - w * Math.sin(r), -cy + u * Math.sin(r) + w * Math.cos(r)]; };

test('rotation, y flip and offset are asymmetric and drill stays put', () => {
  const ts = tris(project({ size_mm: [4, 1], position_mm: [10, 5], angle: 90, offset_mm: [1, 0] }));
  // offset (1,0) -> world (1,0) -> rotated +90 -> (0,1); copper centre (10,-4), long axis along y
  assert.ok(hit(ts, [10, -2.3]) && hit(ts, [10, -5.7]));
  assert.ok(!hit(ts, [10, -6.3]) && !hit(ts, [10, -1.7]) && !hit(ts, [10.7, -4]));
  const th = tris(project({ kind: 'thru_hole', shape: 'circle', size_mm: [3, 3], drill_mm: [0.6, 0.6],
    layers: ['*.Cu'], angle: 90, offset_mm: [1, 0] }));
  assert.ok(!hit(th, [0, 0]) && hit(th, [0, 2.2]) && !hit(th, [0, -0.8]));
});

test('projected net area matches independent 32-segment polygons', () => {
  const g = project({ shape: 'circle', size_mm: [2, 2], position_mm: [1, 1] });
  assert.ok(Array.isArray(g.warnings));
  assert.ok(Math.abs(sampledArea(tris(g), [-0.1, -2.1, 2.1, 0.1]) - poly(1)) < 0.03);
  const ring = tris(project({ kind: 'thru_hole', shape: 'circle', size_mm: [3, 3], drill_mm: [1, 1], layers: ['*.Cu'] }));
  assert.ok(Math.abs(sampledArea(ring, [-1.6, -1.6, 1.6, 1.6]) - (poly(1.5) - poly(0.5))) < 0.05);
});

test('rotated slot is fully open and the annulus area is net of it', () => {
  const c = [3, -2], deg = 30, ts = tris(project({ kind: 'thru_hole', shape: 'oval', size_mm: [4, 2],
    drill_mm: [2.5, 0.8], layers: ['*.Cu'], position_mm: c, angle: deg }));
  for (let u = -1.15; u <= 1.15; u += 0.05) for (let v = -0.3; v <= 0.3; v += 0.05)
    if (Math.max(Math.abs(u) - 0.85, 0) ** 2 + v * v < 0.3 ** 2) assert.ok(!hit(ts, world(c, deg, [u, v])), `copper at ${u},${v}`);
  assert.ok(hit(ts, world(c, deg, [1.6, 0])) && hit(ts, world(c, deg, [0, 0.7])) && !hit(ts, world(c, deg, [0, 1.1])));
  const net = stadium(4, 2) - stadium(2.5, 0.8);
  // The slot's long axis rises 0.5 mm on each side after rotation.
  assert.ok(Math.abs(sampledArea(ts, [0.9, 0.4, 5.1, 3.6]) - net) < 0.06);
  assert.ok(Math.abs(ts.reduce((sum,t) => sum + a2(...t)/2, 0) - net) < 1e-8);
});

test('every triangle is finite and wound CCW with positive area', () => {
  const g = project({ shape: 'roundrect', size_mm: [3, 1.5], corner_radius_mm: 0.4, angle: 45, offset_mm: [0.5, -0.2] });
  assert.ok(g.surfaces.length > 0);
  for (const t of tris(g)) { assert.ok(t.flat().every(Number.isFinite)); assert.ok(a2(...t) > 1e-9); }
});

test("unplated guides surround their holes and unsupported lands stay out of the copper", () => {
  const g = padGeometry([
    pad({ kind: "np_thru_hole", size_mm: [2,1], drill_mm: [2,1] }),
    pad({ shape: "custom" }), pad({ layers: ["F.Paste"] }),
    pad({ has_shape_overrides: true }), pad({ drill_mm: [2,2] }),
  ]);
  assert.equal(g.hasHoles, true);
  assert.equal(g.warnings.length, 3);
  assert.equal(g.surfaces.length, 1);
  assert.ok(!hit(tris(g), [0,0]) && hit(tris(g), [0,0.53]));
});

test("rectangle, vertical slot and rounded rectangle retain the correct area", () => {
  const g = padGeometry([
    pad({ size_mm: [2,1] }),
    pad({ shape: "oval", size_mm: [2,4], drill_mm: [0.8,2], position_mm: [3,0] }),
    pad({ shape: "roundrect", corner_radius_mm: 0.3, size_mm: [3,2], position_mm: [-3,0] }),
  ]);
  assert.deepEqual(g.warnings, []);
  const area = tris(g).reduce((sum, t) => sum + a2(...t)/2, 0);
  assert.ok(Math.abs(area - (2 + stadium(4,2) - stadium(2,0.8) + 6 - 0.36 + poly(0.3))) < 1e-8);
});

test("a concentric through drill consuming the land has a guide, a diagnostic and no copper", () => {
  for (const width of [1, 2.4])
  {
    const data = pad({ kind: "thru_hole", shape: "circle", drill_mm: [width,width], layers: ["*.Cu"] });
    const g = padGeometry([data, pad({ kind: "np_thru_hole", drill_mm: [1,1], position_mm: [4,0] })]);
    assert.equal(g.hasHoles, true);
    assert.equal(g.surfaces.length, 1);
    assert.equal(g.warnings.length, 1);
    assert.match(g.warnings[0], /No copper annulus/);
    assert.ok(!hit(tris(g), [0,0]) && hit(tris(g), [width/2+0.03,0]));
    assert.equal(data.kind, "thru_hole");
    const offset = padGeometry([{ ...data, offset_mm: [0.2,0] }]);
    assert.equal(offset.surfaces.length, 0);
    assert.match(offset.warnings[0], /omitted/);
  }
});

const stack = () => pad({
  kind: "thru_hole", shape: "rect", size_mm: [4,2], layers: ["F.Cu","In1.Cu","B.Cu","F.Mask"],
  angle: 90, position_mm: [8,3], drill_mm: [1,1], has_shape_overrides: true, offset_mm: [0.4,0],
  copper_faces: [
    { layer: "F.Cu", shape: "rect", size_mm: [4,2], offset_mm: [0.4,0] },
    { layer: "In1.Cu", shape: "circle", size_mm: [1.5,1.5], offset_mm: [0,0] },
    { layer: "B.Cu", shape: "circle", size_mm: [3,3], offset_mm: [-0.5,0] },
  ]
});

test("one FPL pad keeps its numbered bore and exact per-layer offsets without changing its source", () => {
  const data = stack();
  const g = padGeometry([data]);
  assert.deepEqual(g.warnings, []);
  assert.deepEqual(g.layers, ["F.Cu","In1.Cu","B.Cu"]);
  assert.deepEqual(copperContours(data,"In2.Cu"), []);
  assert.deepEqual(copperContours(data,"F.Mask"), []);
  for (const [layer,area,inside,outside] of [
    ["F.Cu", 8, 2.3, -1.7],
    ["In1.Cu", poly(0.75), 0.7, 0.85],
    ["B.Cu", poly(1.5), -1.9, 1.1],
  ]) {
    const [face] = copperContours(data, layer);
    assert.equal(face.number, data.number);
    assert.deepEqual(face.position_mm, [8,3]);
    assert.deepEqual(face.drill_mm, [1,1]);
    assert.equal(padView(face, undefined, layer).unknown, false);
    const surfaces = g.surfaces.filter((_,i) => belongs(g.surfaceLayers[i],layer));
    const triangles = tris({surfaces});
    assert.ok(Math.abs(triangles.reduce((sum,t) => sum + a2(...t)/2, 0) - (area - poly(0.5))) < 1e-8);
    // At 90 degrees each face's local X points up. The bore always remains at (8,-3).
    assert.ok(hit(triangles, [8.001,-3+inside]));
    assert.ok(!hit(triangles, [8.001,-3+outside]));
    assert.ok(!hit(triangles, [8.001,-2.53]));
    assert.ok(triangles.every(t => t.every(v => v[2] === 0)));
  }
  assert.deepEqual(data, stack());
});

test("a declared mask opening uses the corresponding outer face and margin", () => {
  const data = stack();
  const extra = {mask:0.1, stacked:false, chamfer:[]};
  const width = layer => copperContours(data,faceLayer(data,layer,extra)).map(face => padView(face,extra,layer).w);
  assert.deepEqual(width("F.Mask"),[4.2]);
  assert.deepEqual(width("B.Mask"),[]);
  data.layers = ["*.Cu","*.Mask"];
  assert.deepEqual(width("B.Mask"),[3.2]);
  assert.equal(faceLayer(data,"B.Mask"),"B.Mask");
});

test("KiCad inner roundrect copper uses its own radius in both previews", () => {
  const data = stack();
  data.layers = ["*.Cu","*.Mask"];
  const inner = data.copper_faces[1];
  Object.assign(inner, { layer: "Inner.Cu", shape: "roundrect", size_mm: [4,2], corner_radius_mm: 0.5 });
  const [face] = copperContours(data, "Inner.Cu");
  const view = padView(face, undefined, "Inner.Cu");
  assert.equal(view.unknown, false);
  assert.equal(view.radius, 0.5);
  const g = padGeometry([data]);
  assert.deepEqual(g.layers, ["F.Cu","Inner.Cu","B.Cu"]);
  assert.deepEqual(g.warnings, []);
  const t = tris({surfaces: [g.surfaces[1]]});
  assert.ok(hit(t,[8.8,-1.3]) && !hit(t,[8.98,-1.02]) && !hit(t,[8,-3]));
  delete inner.corner_radius_mm;
  assert.equal(padView(copperContours(data,"Inner.Cu")[0],undefined,"Inner.Cu").unknown, true);
});

test("an unverified face keeps its envelope and never fabricates copper or hides verified siblings", () => {
  const data = stack();
  data.copper_faces[1].shape = "custom";
  const [face] = copperContours(data, "In1.Cu");
  assert.equal(padView(face, undefined, "In1.Cu").unknown, true);
  const g = padGeometry([data]);
  assert.deepEqual(g.surfaceLayers, [["F.Cu"],["B.Cu"]]);
  assert.equal(g.warnings.length, 1);
  assert.match(g.warnings[0], /Pad 1 on In1.Cu omitted/);
  for (const face of data.copper_faces) { face.shape = "custom"; }
  const onlyBore = padGeometry([data]);
  assert.equal(onlyBore.hasHoles, true);
  assert.deepEqual(onlyBore.surfaceLayers, [[]]);
  const t = tris(onlyBore);
  assert.ok(!hit(t,[8,-3]) && hit(t,[8.53,-3]) && !hit(t,[8.65,-3]));
});

test("shared copper is drawn once and remains available beside layer-specific pads", () => {
  const common = pad({ layers: ["*.Cu"], position_mm: [-2,0] });
  const g = padGeometry([stack(), common]);
  assert.equal(g.surfaces.length, 4);
  for (const layer of g.layers) {
    const surfaces = g.surfaces.filter((_,i) => belongs(g.surfaceLayers[i],layer));
    assert.equal(surfaces.length, 2);
    assert.ok(hit(tris({surfaces}), [-2,0]));
  }
});

const { pinCountNote } = require("../src/parts/pinCount.ts");

test("catalogue counts distinguish repeated lands from extra contacts", () => {
  const check = { pin_numbers: 2, copper_numbers: 2, mapping: [
    { number: "1", indices: [0, 3], reserved: false },
    { number: "2", indices: [1, 4], reserved: true },
  ], unnumbered_copper: 1 };
  const note = (...values) => pinCountNote(values.map(value => ({ name: "Pin Count", value })), check);
  assert.equal(note(), null);
  assert.equal(note(" ", "~"), null);
  assert.equal(note(" 02 "), null);
  assert.equal(pinCountNote([{ name: "Max Pin Count", value: "7" }], check), null);
  assert.match(note("4"), /matches the 4 copper lands across 2 pad numbers/);
  assert.match(note("5"), /differs from the symbol/);
  assert.match(note("2", "4"), /Multiple/);
  for (const bad of ["0", "-1", "3.5", "2e0", "4 pads", "9007199254740993"]) {
    assert.match(note(bad), /positive whole number/);
  }
  assert.match(pinCountNote([{ name: "Pin Count", value: "4" }], { ...check, mapping: null }), /incomplete/);
});

test("off-board terminals do not add PCB lands to a catalogue comparison", () => {
  const check = { pin_numbers: 3, copper_numbers: 2, external_pins: ["X"], mapping: [
    { number: "1", indices: [0] }, { number: "2", indices: [1] },
  ] };
  const note = value => pinCountNote([{ name: "Pin Count", value }], check);
  assert.equal(note("3"), null);
  assert.match(note("2"), /matches the PCB pad numbers.*1 off-board pin/);
  assert.match(note("4"), /2 copper lands and 1 off-board pin/);
});
