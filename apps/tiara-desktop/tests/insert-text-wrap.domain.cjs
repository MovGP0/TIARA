const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextEntryActions } = require("../src/insert-text/actions.ts");
const { TextMemo } = require("../src/insert-text/memo.ts");
const { memoWrapStyle, reflowMemo, wrapMemoForAcceptance } = require("../src/insert-text/wrap.ts");

const mono = (sample) => sample.length * 10;

test("close measures the first line once and uses the same rounded column count for every line", () =>
{
  const samples = [];
  const result = reflowMemo("iiii\r\nabc def ghi\n\nword word\r\n", 38, (sample) =>
  {
    samples.push(sample);
    return 20; // Four narrow characters in 20 pixels, 38 / 20 * 4 rounds to eight columns.
  });
  assert.deepEqual(samples, ["iiii"]);
  assert.equal(result, "iiii\nabc def \nghi\n\nword \nword\n");
  assert.equal(reflowMemo("WWWW\nabc def ghi", 38, () => 40), "WWWW\nabc \ndef \nghi");
});

test("a blank first line uses History, while an empty memo needs no measurement", () =>
{
  assert.equal(reflowMemo("\nabc def ghi", 40, (sample) =>
  {
    assert.equal(sample, "History");
    return mono(sample);
  }), "\nabc \ndef \nghi");
  assert.equal(reflowMemo("", 0, () => assert.fail("measured empty memo")), "");
});

test("breaks preserve tabs, quotes, Unicode, leading and trailing spaces and unbroken words", () =>
{
  const body = "🙂 x\tΩβ\n'one two' three\n\"one two\" three\n  longword \t \nplain";
  const wrapped = reflowMemo(body, 40, mono);
  assert.equal(wrapped, "🙂 \nx\tΩβ\n'one two' \nthree\n\"one two\" \nthree\n  \nlongword \t \nplain");
  assert.equal(wrapped.replaceAll("\n", ""), body.replaceAll("\n", ""));
  assert.equal(reflowMemo("🙂\nabc def ghi", 40, () => 10), "🙂\nabc def \nghi");
  assert.equal(reflowMemo("no-breaks-here", 1, mono), "no-breaks-here");
  assert.equal(reflowMemo("a b c", 1, mono), "a \nb \nc");
});

test("zero and invalid measurements refuse acceptance without corrupting the draft", () =>
{
  for (const invalid of [-1, 0, Infinity, NaN])
  {
    assert.throws(() => reflowMemo("abc", invalid, mono), /measure/);
    assert.throws(() => reflowMemo("abc", 100, () => invalid), /measure/);
  }
  assert.throws(() => reflowMemo("a\ud800b", 100, mono), /Unicode/);
});

test("soft wrap preserves a backward UTF-16 selection and local undo, even when accepting from View", (t) =>
{
  const memo = new TextMemo();
  const range = { start: 0, end: 2, direction: "backward" };
  memo.input("🙂 one two", range);
  const snapshot = memo.getSnapshot();
  assert.deepEqual(memoWrapStyle(true), { wrap: "soft", style: { whiteSpace: "pre-wrap", overflowX: "hidden", overflowY: "auto" } });
  assert.deepEqual(memoWrapStyle(false), { wrap: "off", style: { whiteSpace: "pre", overflowX: "auto", overflowY: "auto" } });
  assert.equal(memo.getSnapshot(), snapshot);
  memo.changeMode("View");
  const label = { style: { display: "none" } };
  const context = { measureText: (sample) => ({ width: mono(sample) }) };
  const textarea = {
    parentElement: label,
    ownerDocument: { createElement: () => ({ getContext: () => context }) },
    get clientWidth() { return label.style.display === "none" ? 0 : 56; },
  };
  const previous = Object.getOwnPropertyDescriptor(globalThis, "getComputedStyle");
  t.after(() =>
  {
    if (previous) { Object.defineProperty(globalThis, "getComputedStyle", previous); }
    else { delete globalThis.getComputedStyle; }
  });
  globalThis.getComputedStyle = () => ({ font: "bold 14px serif", paddingLeft: "8px", paddingRight: "8px" });
  assert.equal(wrapMemoForAcceptance(snapshot.body, textarea), "🙂 \none \ntwo");
  assert.equal(label.style.display, "none");
  assert.equal(context.font, "bold 14px serif");
  context.measureText = () => ({ width: 0 });
  assert.throws(() => wrapMemoForAcceptance(snapshot.body, textarea), /measure/);
  assert.equal(label.style.display, "none");
  assert.deepEqual(memo.getSnapshot().range, range);
  memo.changeMode("Edit");
  assert.equal(memo.undo(), true);
  assert.equal(memo.getSnapshot().body, "");
  assert.equal(memo.redo(), true);
  assert.equal(memo.getSnapshot().body, snapshot.body);
  assert.deepEqual(memo.getSnapshot().range, range);
});

test("Save As and Cancel preserve source and an oversized wrapped submission stays editable", async () =>
{
  const calls = [];
  const errors = [];
  const actions = new TextEntryActions({ session: "text", fileDialogsAvailable: true },
    async (_, action) => { calls.push(action); }, async () => {},
    { busy: () => {}, error: (message) => { if (message) { errors.push(message); } }, close: () => {} });
  const body = "a ".repeat(32_768);
  const memo = new TextMemo(body);
  const wrapped = reflowMemo(body, 50, mono);
  await actions.send({ type: "accept", body: wrapped });
  assert.match(errors[0], /65,536/);
  assert.equal(actions.available, true);
  await actions.saveAs(memo, async (_, source) =>
  {
    assert.equal(source, body);
    return "save";
  }, async (_, handle) => { calls.push(handle); });
  await actions.send({ type: "cancel" });
  assert.deepEqual(calls, ["save", { type: "cancel" }]);
  assert.equal(memo.getSnapshot().body, body);
});
