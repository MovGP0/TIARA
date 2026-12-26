import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import type { Action, Channel, Reply, Status } from "../src/instruments/types";

async function open(page: Page, mode = "transient")
{
  const calls: Action[] = [];
  const sessions = new Map<string, Status>();
  let next = 0;
  let hold = false;
  let unblock: (() => void) | null = null;
  let waiting = false;
  let failure = "";
  const invoke = async (action: Action): Promise<Reply> =>
  {
    calls.push(action);
    const owner = "owner" in action ? action.owner : action.target.session.split("/")[0];
    const status: Status = sessions.get(owner) ?? { owner, revision: "0", session: null, mode: null, ready: false,
      maxFrames: 3, maxReadings: 6, ports: ["voltage"], lastPs: null, devices: [] };
    const devices = status.devices;
    const channels = (ports: Channel[]) => ports.map(({ number, port }) =>
      ({ number, kind: port.type, units: ["V"], frequencyHz: null }));
    if ("target" in action && (status.session !== action.target.session || status.revision !== action.target.revision))
    {
      throw new Error("Stale settings");
    }
    let added: string | null = null;
    switch (action.type)
    {
      case "status": return { type: "status", status, added };
      case "start":
        status.ports = action.mode.type === "digital" ? ["logic"] :
          action.mode.type === "impedance" ? ["impedance"] : ["voltage"];
        status.session = owner + "/" + String(++next);
        status.mode = action.mode;
        status.ready = true;
        status.lastPs = null;
        break;
      case "add":
        added = String(++next);
        devices.push({ instance: added, channels: channels(action.channels) });
        break;
      case "update":
      {
        const device = devices.find(item => item.instance === action.instance);
        if (!device) { throw new Error("Missing instrument"); }
        device.channels = channels(action.channels);
        break;
      }
      case "remove": status.devices = devices.filter(item => item.instance !== action.instance); break;
      case "stop": status.session = null; status.devices = []; status.ready = false; break;
      case "measure": return { type: "measurements", target: action.target,
        readings: devices.flatMap(device => device.channels.map(channel => ({
          instance: device.instance, channel: channel.number, type: device.instance === "2" ? "open" as const : "short" as const,
        }))) };
      case "read":
      {
        if (failure) { throw new Error(failure); }
        const { target, ticks } = action;
        if (ticks.length > status.maxFrames || BigInt(ticks[0]) <= BigInt(status.lastPs ?? -1)) { throw new Error("Invalid ticks"); }
        const frames = ticks.map(atPs => ({ atPs, readings: devices.flatMap(device =>
          device.channels.map(channel => ({ instance: device.instance, channel: channel.number,
            type: "voltage" as const, volts: Number(device.instance) + (owner === "second" ? 100 : 0) }))) }));
        status.lastPs = ticks[ticks.length - 1];
        if (mode === "digital")
        {
          return { type: "frames", target, frames: frames.map(frame => ({ atPs: frame.atPs, readings:
            frame.readings.map(({ instance, channel }) => ({
              instance, channel, type: "logic", level: BigInt(frame.atPs) < 1500n ? "low" : "high",
            })) })) };
        }
        if (hold)
        {
          hold = false;
          waiting = true;
          await new Promise<void>(resolve => { unblock = resolve; });
          waiting = false;
          for (const frame of frames) { for (const reading of frame.readings) { reading.volts = -999; } }
        }
        return { type: "frames", target, frames };
      }
    }
    status.revision = String(Number(status.revision) + 1);
    sessions.set(owner, status);
    return { type: "status", status, added };
  };
  await page.exposeFunction("requestInstrument", invoke);
  await page.addInitScript(() =>
  {
    const client = window as Window & { requestInstrument?: (action: Action) => Promise<Reply> };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: (command: string, args: { action: Action }) =>
      {
        if (command !== "instrument_action") { throw new Error(command); }
        return client.requestInstrument?.(args.action);
      },
    } });
  });
  await page.goto("/tests/fixtures/instrument-stream.html?mode=" + mode);
  const a = page.getByRole("region", { name: "Meter A" });
  const b = page.getByRole("region", { name: "Meter B" });
  if (mode === "transient")
  {
    await expect(a.locator("output")).toHaveText("2,2,2");
    await expect(b.locator("output")).toHaveText("3,3,3");
  }
  return { a, b, calls, sessions,
    fail: (message: string) => { failure = message; },
    hold: async () => { hold = true; await expect.poll(() => waiting).toBe(true); },
    release: () => unblock?.(),
  };
}

test("an edit invalidates the old clock and rebinds both panels on the same document", async ({ page }) =>
{
  const { a, b, calls, sessions, hold, release } = await open(page);
  const invalidate = () =>
  {
    const status = sessions.get("first");
    if (!status) { throw new Error("Missing session"); }
    sessions.set("first", { ...status, devices: [], session: null, ready: false, revision: String(Number(status.revision) + 1) });
  };
  invalidate();
  await expect(a.locator("output")).toHaveText("5,5,5");
  await expect(b.locator("output")).toHaveText("6,6,6");
  await hold();
  invalidate();
  await a.getByText("Change wire").click();
  await expect(a.locator("output")).toHaveText("8,8,8");
  release();
  await expect(b.locator("output")).toHaveText("9,9,9");
  expect(calls.filter(action => action.type === "start")).toHaveLength(3);
});

test("a solver error keeps held channels paused and does not restart the session", async ({ page }) =>
{
  const { a, b, calls, fail } = await open(page);
  await a.getByText("Pause").click();
  fail("The circuit is powered");
  await expect(b.locator("output")).toContainText("powered");
  await expect(a.locator("output")).toHaveText("paused");
  expect(calls.filter(action => action.type === "start")).toHaveLength(1);
});

test("logic panels retain the final sample and stop at the exact end tick", async ({ page }) =>
{
  const { a, calls } = await open(page, "digital");
  await expect(a.locator("output")).toHaveText("low,low,high");
  await page.waitForTimeout(300);
  expect(calls.filter(action => action.type === "read").map(read => read.ticks)).toEqual([[0, 1000, 1500]]);
  await expect(a.locator("output")).toHaveText("low,low,high");
});

test("active meter readings are routed by instance and update their test frequency", async ({ page }) =>
{
  const { a, b, calls } = await open(page, "impedance");
  await expect(a.locator("output")).toHaveText("open");
  await expect(b.locator("output")).toHaveText("short");
  await a.getByText("Change wire").click();
  await expect.poll(() => calls.some(action => action.type === "update" &&
    action.channels[0]?.port.type === "impedance" && action.channels[0].port.frequencyHz === 2000)).toBe(true);
  await expect(a.locator("output")).toHaveText("open");
  expect(calls.some(action => action.type === "read")).toBe(false);
});

test("two panels share the bounded stream and detach independently", async ({ page }) =>
{
  const { a, b, calls, sessions } = await open(page);
  expect(calls.filter(action => action.type === "start")).toHaveLength(1);
  await a.getByText("Pause").click();
  await expect(a.locator("output")).toHaveText("paused");
  await expect.poll(() => sessions.get("first")?.devices[0].channels.length).toBe(0);
  await expect(b.locator("output")).toHaveText("3,3,3");
  await a.getByText("Resume").click();
  await expect(a.locator("output")).toHaveText("2,2,2");
  await a.getByText("Change wire").click();
  await expect.poll(() => calls.filter(c => c.type === "update").length).toBeGreaterThanOrEqual(3);
  await page.getByText("Toggle B").click();
  await expect.poll(() => sessions.get("first")?.devices.length).toBe(1);
  await expect(a.locator("output")).toHaveText("2,2,2");
  await a.getByText("Disconnect").click();
  await expect(a.locator("output")).toHaveText("disconnected");
  await page.getByText("Toggle A").click();
  await expect.poll(() => sessions.get("first")?.session).toBeNull();
  const stopped = calls.length;
  await page.waitForTimeout(300);
  expect(calls).toHaveLength(stopped);
  await page.getByText("Toggle A").click();
  await expect(a.locator("output")).toHaveText("5,5,5");
});

test("old document and closed panels cannot publish delayed samples", async ({ page }) =>
{
  const { a, b, sessions, hold, release } = await open(page);
  await hold();
  await page.getByText("Switch document").click();
  await expect.poll(() => sessions.get("first")?.session).toBeNull();
  await expect(a.locator("output")).toHaveText("105,105,105");
  release();
  await expect(b.locator("output")).toHaveText("106,106,106");
  await hold();
  await page.getByText("Toggle B").click();
  await expect.poll(() => sessions.get("second")?.devices.length).toBe(1);
  release();
  await expect(a.locator("output")).toHaveText("105,105,105");
  await a.getByText("Toggle logic").click();
  await expect(a.locator("output")).toContainText("Unsupported");
  await a.getByText("Toggle logic").click();
  await expect(a.locator("output")).toHaveText("105,105,105");
});
