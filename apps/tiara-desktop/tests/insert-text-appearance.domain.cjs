const assert = require("node:assert/strict");
const { test } = require("node:test");
const { colorRef, colorInput, textColor, styledEquation, defaultProperties, textFont, annotationScale } = require("../src/insert-text/appearance.ts");
const { textToolsMenu } = require("../src/insert-text/menu.ts");

test("equation properties keep Windows color ordering and all six layout percentages", () =>
{
  const properties = { ...defaultProperties, ratios: [80, 11, 72, 22, 32, 45], fontStyle: 13, fontSize: 33, fontColor: colorRef("#964108") };
  assert.equal(properties.fontColor, 0x084196);
  assert.equal(colorInput(properties.fontColor), "#964108");
  assert.equal(textColor(0x80000001), null);
  assert.deepEqual(textFont(properties), { family: "Arial", color: "rgb(150, 65, 8)", bold: true, italic: false, underline: true, strikeout: true });
  assert.equal(annotationScale(properties), 4);
  const content = { lines: [], lineHeight: 1 };
  assert.equal(styledEquation(content), content);
  assert.deepEqual(styledEquation(content, properties), { ...content, exponentSize: 0.8, exponentOverlap: 0.11, indexSize: 0.72,
    indexOverlap: 0.22, fractionDistance: 0.32, specialOverlap: 0.45 });
  assert.deepEqual(content, { lines: [], lineHeight: 1 });
});

test("appearance commands respect entry ownership and legacy popup restrictions", () =>
{
  let active = true;
  const calls = [];
  const menu = textToolsMenu({ available: () => active, selectAll: () => {}, settings: {
    TransparentMnu: { checked: true, run: () => calls.push("transparent") },
    NoneMnu: { checked: false, run: () => calls.push("none") },
    PopupText: { checked: false, reason: "Legacy text has no popup field.", run: () => assert.fail() },
  } });
  const commands = menu.items.flatMap(item => item.children ?? [item]).filter(item => item.run && item.checked !== undefined);
  assert.deepEqual(commands.map(item => [item.id, item.checked, item.disabled]), [
    ["PopupText", false, true], ["TransparentMnu", true, false], ["NoneMnu", false, false],
  ]);
  commands.forEach(item => item.run());
  active = false;
  commands.forEach(item => item.run());
  assert.deepEqual(calls, ["transparent", "none"]);
});

test("uncolored draft text adapts to opaque paints without changing an explicit font", () =>
{
  assert.equal(textFont(undefined, null), undefined);
  assert.equal(textFont(undefined, 0xeeeeee).color, "rgb(0, 0, 0)");
  assert.equal(textFont(undefined, 0x222222).color, "rgb(255, 255, 255)");
  assert.equal(textFont(defaultProperties, 0x222222).color, "rgb(0, 0, 0)");
});

test("generated expressions use ordered literal replacements once and bound expansion", () =>
{
  const { formatResult } = require("../src/insert-text/autoformat.ts");
  const rules = [{ source: "", target: "x" }, { source: "R1", target: "R2" }, { source: "R2", target: "R1" },
    { source: "R1", target: "ignored" }, { source: "+", target: "" }];
  assert.equal(formatResult("R1+R2", { enabled: true, rules }), "R2R1");
  assert.equal(formatResult("R1+R2", { enabled: false, rules }), "R1+R2");
  assert.throws(() => formatResult("xx", { enabled: true, rules: [{ source: "x", target: "a".repeat(33_000) }] }), /size limit/);
});

test("saved frames apply only to new notes and unavailable storage leaves results unchanged", () =>
{
  const { startAppearance, rememberFrame } = require("../src/insert-text/frame.ts");
  const { formatResult } = require("../src/insert-text/autoformat.ts");
  const appearance = { border: "none", background: null, popup: false };
  let saved;
  globalThis.localStorage = { setItem(_, value) { saved = value; }, getItem() { return saved; } };
  try
  {
    const next = { ...appearance, border: "solid", background: 0 };
    rememberFrame(next, 0);
    assert.deepEqual(startAppearance({ appearance }), { appearance: next, color: 0 });
    assert.equal(startAppearance({ appearance, existing: { body: "old" } }).appearance, appearance);
  }
  finally { delete globalThis.localStorage; }
  assert.equal(formatResult("R1+R2"), "R1+R2");
});
