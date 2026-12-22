const assert = require("node:assert/strict");
const { test } = require("node:test");
const { canStartInteractive, canStopInteractive, interactiveModeState } = require("../src/interactive/availability.ts");

test("AC mode reflects the current host and can interrupt work without requiring a circuit", () =>
{
  const status = { owner: "one", mode: "ac", running: false, busy: false };
  const ready = { status, operation: null, error: null };
  assert.deepEqual(interactiveModeState(ready, "one", true, "ac"), { disabled: false, checked: true });
  assert.deepEqual(interactiveModeState(ready, "one", true, "dc"), { disabled: false, checked: false });
  for (const operation of [null, "start", "tick"])
  {
    assert.equal(interactiveModeState({ ...ready, operation, status: { ...status, running: true, busy: true } }, "one", true, "ac").disabled, false);
  }
  for (const operation of ["read", "stop", "mode"])
  {
    assert.equal(interactiveModeState({ ...ready, operation }, "one", true, "ac").disabled, true);
  }
  assert.deepEqual(interactiveModeState(ready, "one", false, "ac"), { disabled: true, checked: true });
  for (const view of [ready, { ...ready, status: null }])
  {
    assert.deepEqual(interactiveModeState(view, "other", true, "ac"), { disabled: true, checked: false });
    assert.deepEqual(interactiveModeState(view, undefined, true, "ac"), { disabled: true, checked: false });
  }
});

test("Start requires an eligible circuit, matching owner and an idle ready host", () =>
{
  const status = { owner: "one", epoch: "1", running: false, busy: false };
  const ready = { status, operation: null, error: null };
  assert.equal(canStartInteractive(ready, "one", true), true);
  assert.equal(canStartInteractive({ ...ready, error: "Previous run failed" }, "one", true), true);
  for (const view of [
    { ...ready, status: null },
    { ...ready, status: { ...status, owner: "other" } },
    { ...ready, status: { ...status, running: true } },
    { ...ready, status: { ...status, busy: true } },
    ...["read", "start", "stop", "tick", "mode"].map((operation) => ({ ...ready, operation })),
  ])
  {
    assert.equal(canStartInteractive(view, "one", true), false);
  }
  assert.equal(canStartInteractive(ready, "one", false), false);
  assert.equal(canStartInteractive(ready, undefined, true), false);
});

test("Stop accepts current running or pending work and rejects idle, stale or already stopping state", () =>
{
  const status = { owner: "one", running: false, busy: false };
  const idle = { status, operation: null, error: null };
  assert.equal(canStopInteractive(idle, "one", true), false);
  for (const view of [
    { ...idle, status: { ...status, running: true } },
    { ...idle, status: { ...status, busy: true } },
    { ...idle, operation: "start" },
    { ...idle, status: { ...status, running: true }, operation: "tick" },
  ])
  {
    assert.equal(canStopInteractive(view, "one", true), true);
    assert.equal(canStopInteractive(view, "other", true), false);
    assert.equal(canStopInteractive(view, "one", false), false);
    assert.equal(canStopInteractive({ ...view, operation: "stop" }, "one", true), false);
  }
  assert.equal(canStopInteractive({ ...idle, status: null, operation: "start" }, "one", true), false);
});
