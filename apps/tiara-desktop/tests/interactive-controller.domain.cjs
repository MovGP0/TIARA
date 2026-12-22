const assert = require("node:assert/strict");
const { test } = require("node:test");
const { InteractiveController, INTERACTIVE_INTERVAL_MS } = require("../src/interactive/controller.ts");

function status(owner = "one", extra = {})
{
  return { owner, epoch: "1", mode: "dc", running: false, busy: false, session: null, notice: null,
    analysis: { sources: [], canRepeat: false, result: null, pages: [], helpAvailable: false }, ...extra };
}
function deferred()
{
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
async function flush()
{
  for (let index = 0; index < 12; index++) { await Promise.resolve(); }
}
function fixture()
{
  const calls = [], accepted = [], errors = [];
  const port = Object.fromEntries(["read", "start", "stop", "mode", "tick"].map((kind) => [kind, (...args) =>
  {
    const pending = deferred(); calls.push({ kind, args, ...pending }); return pending.promise;
  }]));
  const controller = new InteractiveController(port, (value, kind) => accepted.push({ value, kind }), (error) => errors.push(error));
  controller.setOwner("one");
  return { controller, calls, accepted, errors };
}

test("pending meter readings disappear on edit and cannot overwrite a newer circuit", async () =>
{
  const f = fixture();
  const measured = (frequency) => status("one", {
    mode: "ac", running: true, session: "meters", impedances: [{ id: 5, meter: "ZM1", frequency }],
  });
  const values = () => f.controller.getSnapshot().status.impedances;
  f.calls[0].resolve(measured(1000));
  await flush();
  assert.equal(values()[0].frequency, 1000);
  f.controller.sourceChanged();
  assert.equal(values(), undefined);
  assert.equal(f.calls[1].kind, "tick");
  f.controller.sourceChanged();
  f.calls[1].resolve(measured(50));
  await flush();
  assert.equal(values(), undefined);
  assert.equal(f.accepted.at(-1).value.impedances, undefined);
  assert.equal(f.calls[2].kind, "tick");
  f.calls[2].resolve(measured(120));
  await flush();
  assert.equal(values()[0].frequency, 120);
});

test("the reference interval is 100 ms and idle non-transient pulses send no RPCs", async () =>
{
  assert.equal(INTERACTIVE_INTERVAL_MS, 100);
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  for (let index = 0; index < 100; index++) { f.controller.pulse(); }
  assert.equal(f.calls.length, 1);
});

test("Start is single, stamped, and a priority Stop ignores its late result", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.start(); void f.controller.start();
  assert.equal(f.calls.length, 2);
  assert.deepEqual(f.calls[1].args, [{ owner: "one", epoch: "1" }]);
  void f.controller.stop();
  assert.equal(f.calls[2].kind, "stop");
  f.calls[2].resolve(status("one", { epoch: "2" })); await flush();
  f.calls[1].resolve(status("one", { running: true, session: "old" })); await flush();
  assert.equal(f.accepted.filter((item) => item.kind === "start").length, 0);
  assert.equal(f.controller.getSnapshot().status.running, false);
});

test("old-owner results and failures cannot alter a new document", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush(); void f.controller.start();
  f.controller.setOwner("two");
  const read = f.calls.findLast((call) => call.kind === "read");
  read.resolve(status("two")); await flush();
  f.calls[1].reject(new Error("Old worker")); await flush();
  assert.equal(f.controller.getSnapshot().status.owner, "two"); assert.deepEqual(f.errors, []);
  assert.equal(f.accepted.filter((item) => item.value.owner === "one" && item.kind === "start").length, 0);
});

test("source edits coalesce while a worker is pending and Transient never schedules overlapping ticks", async () =>
{
  const f = fixture();
  f.calls[0].resolve(status("one", { mode: "transient", running: true, session: "live" })); await flush();
  f.controller.pulse();
  for (let index = 0; index < 100; index++) { f.controller.pulse(); f.controller.sourceChanged(); }
  assert.equal(f.calls.length, 2); assert.equal(f.calls[1].kind, "tick");
  f.calls[1].resolve(status("one", { mode: "transient", running: true, session: "live" })); await flush();
  assert.equal(f.calls.length, 2);
  f.controller.pulse(); assert.equal(f.calls.length, 3);
});

test("DC updates after an edit, coalesces pending edits, and mode changes use the latest host revision", async () =>
{
  const f = fixture(); f.calls[0].resolve(status("one", { running: true, session: "live" })); await flush();
  f.controller.sourceChanged(); f.controller.sourceChanged(); f.controller.sourceChanged();
  assert.equal(f.calls.length, 2);
  f.calls[1].resolve(status("one", { running: true, session: "live" })); await flush();
  assert.equal(f.calls[2].kind, "tick");
  f.calls[2].resolve(status("one", { running: true, session: "live" })); await flush();
  void f.controller.selectMode("ac");
  assert.deepEqual(f.calls[3].args, ["ac", { owner: "one", epoch: "1" }]);
  f.calls[3].resolve(status("one", { epoch: "2", mode: "ac" })); await flush();
  void f.controller.start(); assert.deepEqual(f.calls[4].args, [{ owner: "one", epoch: "2" }]);
});

test("AC selection waits for the host, preserves a same-mode live session and does not start calculation", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.selectMode("ac");
  assert.equal(f.controller.getSnapshot().status.mode, "dc");
  f.calls[1].resolve(status("one", { epoch: "2", mode: "ac" })); await flush();
  for (let index = 0; index < 10; index++) { f.controller.pulse(); }
  assert.deepEqual(f.calls.map((call) => call.kind), ["read", "mode"]);
  assert.equal(f.controller.getSnapshot().status.mode, "ac");
  void f.controller.start();
  f.calls[2].resolve(status("one", { epoch: "2", mode: "ac", running: true, session: "ac-live" })); await flush();
  void f.controller.selectMode("ac");
  f.calls[3].resolve(status("one", { epoch: "2", mode: "ac", running: true, session: "ac-live" })); await flush();
  assert.equal(f.controller.getSnapshot().status.session, "ac-live");
  assert.equal(f.controller.getSnapshot().status.running, true);
  assert.equal(f.calls.filter((call) => call.kind === "start").length, 1);
});

test("DC selection supersedes a pending AC refresh and waits for an explicit Start", async () =>
{
  const f = fixture();
  f.calls[0].resolve(status("one", { mode: "ac", running: true, session: "ac-live" })); await flush();
  f.controller.sourceChanged();
  assert.equal(f.calls[1].kind, "tick");
  void f.controller.selectMode("dc");
  assert.deepEqual(f.calls[2].args, ["dc", { owner: "one", epoch: "1" }]);
  f.calls[2].resolve(status("one", { epoch: "2", mode: "dc" })); await flush();
  f.calls[1].resolve(status("one", { mode: "ac", running: true, session: "ac-live" })); await flush();
  const read = f.calls.findLast((call) => call.kind === "read");
  read.resolve(status("one", { epoch: "2", mode: "dc" })); await flush();
  assert.equal(f.controller.getSnapshot().status.mode, "dc");
  assert.equal(f.controller.getSnapshot().status.running, false);
  assert.equal(f.calls.some((call) => call.kind === "start"), false);
  void f.controller.start();
  assert.deepEqual(f.calls.at(-1).args, [{ owner: "one", epoch: "2" }]);
});

test("Transient selection stays idle until Start then advances from clock pulses", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.selectMode("transient");
  f.calls[1].resolve(status("one", { epoch: "2", mode: "transient" })); await flush();
  for (let index = 0; index < 10; index++) { f.controller.pulse(); }
  assert.deepEqual(f.calls.map((call) => call.kind), ["read", "mode"]);
  void f.controller.start();
  f.calls[2].resolve(status("one", { epoch: "2", mode: "transient", running: true, session: "transient-live" })); await flush();
  f.controller.pulse();
  assert.equal(f.calls[3].kind, "tick");
  assert.deepEqual(f.calls[3].args, ["transient-live"]);
  f.calls[3].resolve(status("one", { epoch: "2", mode: "transient", running: true, session: "transient-live" })); await flush();
  f.controller.pulse();
  assert.equal(f.calls[4].kind, "tick");
});

test("Single Shot selection and completion schedule no continuing work", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.selectMode("transientSingleShot");
  f.calls[1].resolve(status("one", { epoch: "2", mode: "transientSingleShot" })); await flush();
  f.controller.pulse();
  assert.deepEqual(f.calls.map((call) => call.kind), ["read", "mode"]);
  void f.controller.start();
  f.calls[2].resolve(status("one", { epoch: "2", mode: "transientSingleShot", busy: true })); await flush();
  f.controller.pulse();
  assert.equal(f.calls[3].kind, "read");
  f.calls[3].resolve(status("one", { epoch: "2", mode: "transientSingleShot" })); await flush();
  for (let index = 0; index < 10; index++) { f.controller.pulse(); f.controller.sourceChanged(); }
  assert.equal(f.calls.length, 4);
  assert.equal(f.calls.some((call) => call.kind === "tick"), false);
  void f.controller.start();
  assert.equal(f.calls[4].kind, "start");
});

test("Digital mode calculates after Start and edits, while idle clock pulses do no work", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.selectMode("digital");
  f.calls[1].resolve(status("one", { epoch: "2", mode: "digital" })); await flush();
  f.controller.pulse(); f.controller.sourceChanged();
  assert.deepEqual(f.calls.map((call) => call.kind), ["read", "mode"]);
  void f.controller.start();
  f.calls[2].resolve(status("one", { epoch: "2", mode: "digital", running: true, session: "digital-live" })); await flush();
  for (let index = 0; index < 10; index++) { f.controller.pulse(); }
  assert.equal(f.calls.length, 3);
  f.controller.sourceChanged();
  assert.equal(f.calls[3].kind, "tick");
  assert.deepEqual(f.calls[3].args, ["digital-live"]);
  f.calls[3].resolve(status("one", { epoch: "2", mode: "digital", running: true, session: "digital-live" })); await flush();
  f.controller.pulse();
  assert.equal(f.calls.length, 4);
});

test("pausing rejects pending UI writes and resumes from authoritative status", async () =>
{
  const f = fixture(); f.calls[0].resolve(status("one", { running: true, session: "live" })); await flush();
  f.controller.sourceChanged(); f.controller.setPaused(true);
  f.calls[1].resolve(status("one", { running: true, session: "old-data" })); await flush();
  assert.equal(f.accepted.length, 1);
  f.controller.setPaused(false);
  assert.equal(f.calls[2].kind, "read");
  f.calls[2].resolve(status("one", { epoch: "3" })); await flush();
  assert.equal(f.controller.getSnapshot().status.epoch, "3");
});

test("host busy state is polled, but stopped states do not create a read loop", async () =>
{
  const f = fixture(); f.calls[0].resolve(status("one", { busy: true, session: "starting" })); await flush();
  assert.equal(f.calls.length, 1); f.controller.pulse(); assert.equal(f.calls.length, 2);
  f.calls[1].resolve(status()); await flush(); f.controller.pulse(); assert.equal(f.calls.length, 2);
});

test("read failures are reported once and mismatched owners are never adopted", async () =>
{
  const f = fixture(); f.calls[0].reject(new Error("Disconnected")); await flush();
  assert.match(f.errors[0], /Disconnected/);
  f.controller.pulse(); assert.equal(f.calls.length, 1);
  f.controller.refresh(); f.calls[1].resolve(status("wrong")); await flush();
  assert.equal(f.controller.getSnapshot().status, null);
});

test("a rejected Start revision is a status refresh and transport failures stop automatic polling", async () =>
{
  const f = fixture(); f.calls[0].resolve(status()); await flush();
  void f.controller.start();
  f.calls[1].resolve(status("one", { epoch: "2" })); await flush();
  assert.equal(f.accepted.at(-1).kind, "read");
  void f.controller.start();
  f.calls[2].resolve(status("one", { epoch: "2", mode: "transient", running: true, session: "live" })); await flush();
  f.controller.pulse(); f.calls[3].reject(new Error("Disconnected")); await flush();
  assert.equal(f.calls[4].kind, "read");
  f.calls[4].reject(new Error("Disconnected")); await flush();
  for (let index = 0; index < 100; index++)
  {
    f.controller.pulse();
  }
  assert.equal(f.calls.length, 5);
});
