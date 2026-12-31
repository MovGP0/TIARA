const assert = require("node:assert/strict");
const { test } = require("node:test");
const { annotationTextLines } = require("../src/annotationText.ts");

function note(text, purpose = "GlobalParameters", kind = "Text")
{
  return { id: 1, kind, purpose, at: { x: 4, y: 8 }, text };
}

test("typed parameter text hides a complete configuration block and preserves visible lines", () =>
{
  assert.deepEqual(annotationTextLines(note("Supply=12\r\n@ Configuration begin\r\nBias\r\n.@ Configuration end\r\nLoad=3\r\n")), ["Supply=12", "Load=3"]);
  assert.deepEqual(annotationTextLines(note("@ Configuration begin\nBias\n.@ Configuration end")), []);
});

test("ordinary notes and malformed configuration blocks keep their literal text", () =>
{
  const text = "@ Configuration begin\nBias\n.@ Configuration end";
  assert.deepEqual(annotationTextLines(note(text, null)), text.split("\n"));
  assert.deepEqual(annotationTextLines(note(text, "GlobalParameters", "Input")), text.split("\n"));
  assert.deepEqual(annotationTextLines(note("Supply=12\n@ Configuration begin\nBias")), ["Supply=12", "@ Configuration begin", "Bias"]);
});

test("native visibility metadata is hidden only on a complete, trailing parameter paragraph", () =>
{
  const compact = "@ Configuration beginAlpha,Beta,.@ Configuration end";
  assert.deepEqual(annotationTextLines(note(`Load=3\r\n${compact}\r\n`)), ["Load=3"]);
  assert.deepEqual(annotationTextLines(note(compact)), []);
  assert.deepEqual(annotationTextLines(note(compact, null)), [compact]);
  assert.deepEqual(annotationTextLines(note(compact, "SpiceCommands")), [compact]);
  assert.deepEqual(annotationTextLines(note(`${compact}\nLoad=3`)), [compact, "Load=3"]);
  assert.deepEqual(annotationTextLines(note("@ Configuration beginAlpha,")), ["@ Configuration beginAlpha,"]);
});

test("SPICE command text keeps every line literal, including parameter configuration markers", () =>
{
  const text = ".TRAN 1n 1u\n@ Configuration begin\nBias\n.@ Configuration end\n.AC dec 10 1 1k";
  assert.deepEqual(annotationTextLines(note(text, "SpiceCommands")), text.split("\n"));
});

test("line splitting matches Rust lines including empty and trailing lines", () =>
{
  assert.deepEqual(annotationTextLines(note("")), []);
  assert.deepEqual(annotationTextLines(note("\n")), [""]);
  assert.deepEqual(annotationTextLines(note("a\n\n")), ["a", ""]);
  assert.deepEqual(annotationTextLines(note("a\rb")), ["a\rb"]);
  assert.deepEqual(annotationTextLines(note("a\r")), ["a\r"]);
});

test("typed equation source requires its renderer while legacy and explicit plain notes stay literal", () =>
{
  const plain = note("\\f(n,d)", null);
  assert.deepEqual(annotationTextLines(plain), ["\\f(n,d)"]);
  assert.deepEqual(annotationTextLines({ ...plain, textFormat: "Plain" }), ["\\f(n,d)"]);
  assert.deepEqual(annotationTextLines({ ...plain, textFormat: "Tina" }), ["Formatted text renderer required."]);
});
