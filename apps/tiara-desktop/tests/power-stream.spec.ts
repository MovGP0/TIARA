import { expect, test } from "@playwright/test";
import { InstrumentStream } from "../src/instruments/stream";
import { Recording } from "../src/instruments/recording";
import type { Action, Reply, Status, View } from "../src/instruments/types";
import { legacy, reading } from "./fixtures/load";

test("pausing a bench waits for an outstanding sample before a one-picosecond step", async () =>
{
  const owner = "sheet";
  const key = Symbol();
  const status: Status = { owner, revision: "0", session: null, mode: null, ready: false, lastPs: null,
    devices: [], ports: ["voltage"], maxFrames: 100, maxReadings: 100 };
  let release = () => {};
  let reads = 0;
  let closed = false;
  const port = async (action: Action): Promise<Reply> =>
  {
    if (action.type === "start") { status.session = "sheet/0"; status.mode = action.mode; status.ready = true; }
    if (action.type === "stop") { status.session = null; status.devices = []; }
    if (action.type === "addLoad")
    {
      status.devices = [{ instance: "1", channels: [], load: {
        settings: legacy(), enabled: [true], readings: [reading("cc", 5, 1)],
      } }];
    }
    if (action.type === "acquire")
    {
      reads++;
      await new Promise<void>(resolve => { release = resolve; });
      status.lastPs = Number.MAX_SAFE_INTEGER;
    }
    if (action.type === "advancePower")
    {
      expect(action.deltaPs).toBe(1);
      expect(status.lastPs).toBe(Number.MAX_SAFE_INTEGER);
      status.lastPs = "9007199254740992";
    }
    return { type: "status", status: structuredClone(status), added: action.type === "addLoad" ? "1" : null };
  };
  const views: View[] = [];
  const log = new Recording();
  const stream = new InstrumentStream(owner, port, () => { closed = true; });
  stream.set(key, { mode: { type: "dc" }, frames: 1, stepPs: 1, channels: [],
    power: { initial: legacy(), circuit: "test", device: "load" } }, view =>
  {
    views.push(view);
    if (view.state === "live") { log.append(view); }
  });
  try
  {
    await expect.poll(() => reads).toBe(1);
    const paused = stream.power(key, { clockPaused: true });
    release();
    await paused;
    await expect.poll(() => views.at(-1)).toMatchObject({ clockPaused: true, lastPs: Number.MAX_SAFE_INTEGER });
    await stream.power(key, { advancePs: 1 });
    await expect.poll(() => views.at(-1)).toMatchObject({ clockPaused: true, lastPs: "9007199254740992" });
    await stream.power(key, { clockPaused: true });
    expect(reads).toBe(1);
    expect(log.csv().trim().split("\n").slice(1).map(row => row.split(",")[2]))
      .toEqual(["9007199254740991", "9007199254740991", "9007199254740991",
        "9007199254740992", "9007199254740992", "9007199254740992"]);
  }
  finally { stream.remove(key); release(); }
  await expect.poll(() => closed).toBe(true);
});
