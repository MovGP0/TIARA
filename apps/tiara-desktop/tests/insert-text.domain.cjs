const assert = require("node:assert/strict");
const { test } = require("node:test");
const { textEntryError } = require("../src/insert-text/domain.ts");
const { annotationTextLines } = require("../src/annotationText.ts");

test("plain text preserves multiline Unicode and configuration-looking lines literally", () =>
{
  const text = "Voltage = 5 V\nΩ ≤ 10\n@ Configuration begin\nKeep literal\n.@ Configuration end";
  assert.equal(textEntryError(text), undefined);
  assert.equal(textEntryError("\tCRLF\r\n"), undefined);
  assert.equal(textEntryError(""), undefined);
  assert.deepEqual(annotationTextLines({ kind: "Text", text }), text.split("\n"));
});

test("entry limits use UTF-8 bytes and reject control characters before submission", () =>
{
  assert.equal(textEntryError("Ω".repeat(32_768)), undefined);
  assert.match(textEntryError("Ω".repeat(32_769)), /UTF-8 bytes/);
  for (const control of ["\0", "\u000b", "\u001b", "\u007f", "\u0085"])
  {
    assert.match(textEntryError(`before${control}after`), /control character/);
  }
});
