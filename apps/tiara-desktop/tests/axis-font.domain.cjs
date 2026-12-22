const assert = require("node:assert/strict");
const { test } = require("node:test");
const { fontColorChannels, fontColor, fontStyle } = require("../src/analysis-results/axes.ts");

test("RGB and theme fonts use opaque alpha while explicit RGBA retains all bytes", () =>
{
  assert.deepEqual(fontColorChannels(null), { rgb: "#ffffff", alpha: 255 });
  assert.deepEqual(fontColorChannels("#a1B2c3"), { rgb: "#a1B2c3", alpha: 255 });
  for (let alpha = 0; alpha <= 255; alpha++)
  {
    const color = `#123456${alpha.toString(16).padStart(2, "0")}`;
    assert.deepEqual(fontColorChannels(color), { rgb: "#123456", alpha });
    const edited = fontColor("#abcdef", alpha);
    assert.equal(fontColorChannels(edited).alpha, alpha);
    assert.equal(fontColorChannels(edited).rgb, "#abcdef");
  }
});

test("changing RGB preserves alpha and changing alpha preserves RGB without modifying source fonts", () =>
{
  const original = { family: "Arial", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: "#12345680" };
  const channels = fontColorChannels(original.color);
  const changedRgb = { ...original, color: fontColor("#aabbcc", channels.alpha) };
  assert.equal(changedRgb.color, "#aabbcc80");
  const changedAlpha = { ...original, color: fontColor(channels.rgb, 0) };
  assert.equal(changedAlpha.color, "#12345600");
  assert.equal(original.color, "#12345680");
  assert.equal(fontColor(channels.rgb, 255), "#123456");
});

test("the shared plot font style keeps the exact RGBA fill and independent text styles", () =>
{
  const font = { family: "Cambria Math", sizePoints: 14, bold: true, italic: true, underline: true, strikeout: true, color: "#80402040" };
  assert.deepEqual(fontStyle(font), { fontFamily: "Cambria Math", fontSize: "14pt", fontWeight: "bold", fontStyle: "italic", textDecoration: "underline line-through", fill: "#80402040" });
  assert.equal(fontStyle({ ...font, color: "#12345600" }).fill, "#12345600");
  assert.equal(fontStyle({ ...font, color: null }).fill, undefined);
});

test("color edits refuse invalid RGB and non-byte alpha without clamping or rounding", () =>
{
  for (const color of ["#123", "#1234567", "#1234567z", " #123456", "red"])
  {
    assert.throws(() => fontColorChannels(color), /Axis font/);
    assert.throws(() => fontColor(color, 128), /Axis font/);
  }
  for (const alpha of [-1, 256, 0.5, NaN, Infinity]) { assert.throws(() => fontColor("#123456", alpha), /Axis font alpha/); }
});
