import { expect, test } from "@playwright/test";
import { InstrumentStream } from "../src/instruments/stream";
import type { LcrPanel } from "../src/instruments/lcrTypes";
import type { Action, Reply, Status, View } from "../src/instruments/types";

test("rapid keys serialize, a rejected key keeps the good profile, and edits rebind that profile", async () =>
{
  const owner = "sheet";
  const key = Symbol();
  const status: Status = { owner, revision: "0", session: null, mode: null, ready: false, lastPs: null,
    devices: [], ports: ["schematicLcr"], maxFrames: 100, maxReadings: 100 };
  const panel: LcrPanel = { profile: { settings: { function: "auto", frequency: "khz1", model: "series", secondary: "phase" },
    representation: "component", angle: "deg", limits: [], threshold: 10 }, display: null, resolution: null, hold: "live", recording: null,
    samples: 0, nullReference: null, comparison: null, verdict: null, factory: [], prompt: null, calibrated: false };
  const bound: number[] = [];
  const calls: string[] = [];
  const views: View[] = [];
  let release = () => {};
  let reads = 0;
  let closed = false;
  function invalidate()
  {
    status.session = null;
    status.devices = [];
    status.ready = false;
    status.revision = String(Number(status.revision) + 1);
  }
  const port = async (action: Action): Promise<Reply> =>
  {
    calls.push(action.type);
    if ("target" in action && (action.target.session !== status.session || action.target.revision !== status.revision))
    {
      throw new Error("Stale settings");
    }
    if (action.type === "measure")
    {
      if (++reads === 1) { await new Promise<void>(resolve => { release = resolve; }); }
      return { type: "measurements", target: action.target, readings: [{ instance: "1", channel: 0, type: "lcr", panel }] };
    }
    if (action.type === "start") { status.session = "sheet/" + status.revision; status.mode = action.mode; status.ready = true; }
    if (action.type === "stop") { invalidate(); }
    if (action.type === "add")
    {
      const connection = action.channels[0].port;
      if (connection.type !== "schematicLcr") { throw new Error("Wrong channel"); }
      if (connection.profile.settings.frequency !== "khz1") { throw new Error("Frequency conflict"); }
      bound.push(connection.profile.threshold);
      status.devices = [{ instance: "1", channels: [{ number: 0, kind: "schematicLcr", frequencyHz: 1000, units: [], lcr: panel }] }];
    }
    if (action.type === "lcr")
    {
      await new Promise(resolve => setTimeout(resolve, 10));
      if (action.control.type !== "threshold") { throw new Error("Incompatible drive"); }
      panel.profile.threshold = action.control.degrees;
    }
    if (action.type !== "status") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status: structuredClone(status), added: action.type === "add" ? "1" : null };
  };
  const stream = new InstrumentStream(owner, port, () => { closed = true; });
  stream.set(key, { mode: { type: "impedance" }, frames: 1, stepPs: 1, channels: [{
    number: 0, port: { type: "schematicLcr", meter: 7, profile: structuredClone(panel.profile) },
  }] }, view => views.push(view));
  try
  {
    await expect.poll(() => reads).toBe(1);
    const first = stream.press(key, 0, { type: "threshold", degrees: 15 });
    const last = stream.press(key, 0, { type: "threshold", degrees: 25 });
    release();
    expect((await first).profile.threshold).toBe(15);
    expect((await last).profile.threshold).toBe(25);
    await expect(stream.press(key, 0, { type: "dcr" })).rejects.toThrow("Incompatible drive");
    await expect.poll(() => views.at(-1)?.state).toBe("live");
    expect(calls).not.toContain("update");
    expect(bound).toEqual([10]);
    const conflict = Symbol();
    const other: View[] = [];
    const otherProfile = structuredClone(panel.profile);
    otherProfile.settings.frequency = "khz10";
    stream.set(conflict, { mode: { type: "impedance" }, frames: 1, stepPs: 1, channels: [{
      number: 0, port: { type: "schematicLcr", meter: 7, profile: otherProfile },
    }] }, view => other.push(view));
    const prior = reads;
    await expect.poll(() => other.at(-1)?.state).toBe("error");
    await expect.poll(() => reads).toBeGreaterThan(prior);
    expect(views.at(-1)?.state).toBe("live");
    stream.remove(conflict);
    await expect.poll(() => reads).toBeGreaterThan(prior + 1);
    invalidate();
    await expect.poll(() => bound).toEqual([10, 25]);
    expect(views.some(view => view.state === "error")).toBe(false);
    const pending = stream.press(key, 0, { type: "reset" });
    stream.remove(key);
    await expect(pending).rejects.toThrow();
    await expect.poll(() => closed).toBe(true);
  }
  finally { stream.remove(key); release(); }
});
