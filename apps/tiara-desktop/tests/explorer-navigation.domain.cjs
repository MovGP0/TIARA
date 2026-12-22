// Pure camera mathematics only: no DOM, browser, Tauri, screenshots or UI driver.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const { panToComponent } = require("../src/component-explorer/navigation.ts");

test("a fully visible object preserves the camera, scale and automatic-fit mode", () =>
{
  const camera = { x: 0, y: 0, scale: 1, fit: "pageWidth" };
  assert.equal(panToComponent(camera, { x: 10, y: 5 }, 480, 240, 12), camera);
});

test("an off-screen object uses the reference margin capped at half the viewport", () =>
{
  const camera = { x: 0, y: 0, scale: 1, fit: "wholePage" };
  const next = panToComponent(camera, { x: 50, y: 5 }, 480, 240, 12);
  assert.deepEqual(next, { x: 12 - (50 + 20 - 40 + 1) * 12, y: 12 - (5 - 10) * 12, scale: 1 });
  assert.equal(next.fit, undefined);
});

test("negative sheet coordinates remain revealable without changing zoom", () =>
{
  const next = panToComponent({ x: 0, y: 0, scale: 2 }, { x: -50, y: -30 }, 480, 240, 12);
  assert.equal(next.scale, 2);
  const x = -50 * 12 * next.scale + next.x;
  const y = -30 * 12 * next.scale + next.y;
  assert.ok(x >= 0 && x + 12 * next.scale <= 480);
  assert.ok(y >= 0 && y + 12 * next.scale <= 240);
});

test("empty viewport dimensions do not change a camera", () =>
{
  const camera = { x: 25, y: -30, scale: 0.5 };
  assert.equal(panToComponent(camera, { x: 100, y: 100 }, 0, 300, 12), camera);
  assert.equal(panToComponent(camera, { x: 100, y: 100 }, 400, 0, 12), camera);
});

test("the entire one-square object must be visible before panning is skipped", () =>
{
  const camera = { x: 0, y: 0, scale: 1 };
  assert.equal(panToComponent(camera, { x: 39, y: 5 }, 480, 240, 12), camera);
  assert.notEqual(panToComponent(camera, { x: 40, y: 5 }, 480, 240, 12), camera);
});
