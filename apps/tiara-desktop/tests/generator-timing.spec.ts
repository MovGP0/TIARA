import { expect, test, type Locator, type Page } from "@playwright/test";
import { placedGenerator, sine } from "./fixtures/generator";

async function placed(page: Page)
{
  const generator = await placedGenerator(page);
  const { panel, field, calls } = generator;
  const timing = panel.getByRole("region", { name: "Generator timing" });
  const marker = panel.getByRole("checkbox", { name: "Marker", exact: true });
  const readout = (name: string) => panel.getByLabel(name, { exact: true });
  const events = () => calls.flatMap(action => action.type === "generator" && typeof action.control === "object" &&
    ("trigger" in action.control || "external" in action.control) ? [action.control] : []);
  async function reject(name: string, value: string)
  {
    const input = field(name);
    await input.fill(value);
    await input.press("Enter");
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await input.press("Escape");
  }
  return { ...generator, timing, marker, readout, reject, events };
}

function trace(panel: Locator)
{
  return panel.getByRole("img").locator("polyline").evaluate(el =>
    Array.from((el as SVGPolylineElement).points, point => (56 - point.y) / 49));
}

test("a placed logarithmic sweep includes both holds, linear return and geometric marker time", async ({ page }) =>
{
  const { panel, button, field, edit, select, marker, readout, timing, reject, wave, capture } = await placed(page);
  await button("Sweep").click();
  await expect(select("Sweep type")).toHaveValue("linear");
  await expect(field("Step points")).toBeDisabled();
  await expect(field("Marker frequency")).toBeDisabled();
  await expect(timing).toContainText("halfway through the full sweep, including holds and return");
  await capture("sweep");
  await select("Sweep type").selectOption("log");
  await edit("Frequency", "250 Hz");
  await edit("Stop frequency", "1 kHz");
  await edit("Sweep time", "2 ms");
  for (const name of ["Start hold", "Stop hold", "Return time"]) { await reject(name, "-1 ms"); }
  await edit("Start hold", "500 us");
  await edit("Stop hold", "500 us");
  await edit("Return time", "1 ms");
  await marker.check();
  await expect(field("Marker frequency")).toHaveValue("625 Hz");
  await reject("Marker frequency", "249 Hz");
  await edit("Marker frequency", "500 Hz");
  await expect.poll(() => wave().sweep).toMatchObject({ kind: "log", trigger: "internal",
    startHoldSeconds: 0.0005, stopHoldSeconds: 0.0005, returnSeconds: 0.001, markerHz: 500 });
  await expect(readout("Cycle time")).toHaveText("4 ms");
  await expect(readout("Marker time")).toHaveText("1.5 ms");
  await button("Output 1").click();
  await expect(timing).toContainText("Running");
  await expect(readout("Marker output")).toHaveText("High");
  await expect(readout("Frequency now")).toHaveText("250 Hz");
  await expect(panel).toContainText("Preview · 4 ms");
  const samples = await trace(panel);
  const sine = (cycles: number) => Math.sin(2 * Math.PI * cycles);
  expect(samples[32]).toBeCloseTo(sine(0.125), 3);
  // Halfway through the log ramp the instantaneous frequency has doubled.
  expect(samples[96]).toBeCloseTo(sine(0.125 + 0.5 / Math.log(4)), 3);
  expect(samples[256]).toBeCloseTo(sine(0.125 + 1.5 / Math.log(4) + 0.5 + 0.625), 3);
  await capture("sweep-log");
  await marker.uncheck();
  await expect.poll(() => wave().sweep?.markerHz).toBeNull();
  await expect(field("Marker frequency")).toHaveValue("625 Hz");
  await expect(readout("Marker output")).toHaveText("High");
  expect(wave(2).mode).toBe("continuous");
});

test("descending step sweeps limit the point count and display equal dwell times on the selected channel", async ({ page }) =>
{
  const { button, channel, select, field, edit, marker, timing, reject, readout, wave, capture, panel } = await placed(page);
  await channel(2);
  await button("Sweep").click();
  await select("Sweep type").selectOption("step");
  await expect(timing).toContainText("halfway through the full sweep, including holds and return");
  await expect(field("Step points")).toHaveValue("2");
  for (const invalid of ["1", "2.5", "1025"]) { await reject("Step points", invalid); }
  await edit("Step points", "1024");
  await expect.poll(() => wave(2).sweep?.points).toBe(1024);
  await edit("Step points", "4");
  await edit("Stop frequency", "250 Hz");
  await edit("Sweep time", "4 ms");
  await marker.check();
  await expect(timing).toContainText("step closest to the marker");
  await expect(readout("Step time")).toHaveText("1 ms");
  // The arithmetic center is halfway between 750 and 500 Hz. Take the later step.
  await expect(readout("Marker time")).toHaveText("2 ms");
  await button("Output 2").click();
  await expect(timing).toContainText("Running");
  await expect.poll(() => wave(2)).toMatchObject({ mode: "sweep", frequencyHz: 1000, stopHz: 250,
    sweepSeconds: 0.004, sweep: { kind: "step", points: 4, markerHz: 625 } });
  const samples = await trace(panel);
  // The cumulative phase after successive dwells is 1, 1.75, 2.25 and 2.5 turns.
  for (const [i, y] of [0, -1, 1, 0].entries()) { expect(samples[(i + 1) * 64]).toBeCloseTo(y, 3); }
  await capture("sweep-step");
  await channel(1);
  await expect(button("Continuous")).toHaveAttribute("aria-pressed", "true");
  await expect(field("Frequency")).toHaveValue("1 kHz");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "false");
});

test("manual and falling TTL sweeps arm only the chosen output and do not save live trigger events", async ({ page }) =>
{
  const { button, channel, edit, select, timing, events, saved, source, capture, marker, readout } = await placed(page);
  await channel(2);
  await button("Sweep").click();
  await edit("Sweep time", "2 ms");
  await marker.check();
  await select("Trigger source").selectOption("manual");
  const trigger = button("Trigger");
  await expect(trigger).toBeDisabled();
  await button("Output 2").click();
  await expect(timing).toContainText("Waiting");
  await expect(readout("Marker output")).toHaveText("Low");
  await trigger.click();
  await expect(timing).toContainText("Running");
  await expect(trigger).toBeDisabled();
  await expect(readout("Marker output")).toHaveText("High");
  // Simulate the end of one scan in the next independent CH1 acknowledgement.
  Object.assign(source().timing![1], { state: "waiting", markerHigh: false });
  await button("Output 1").click();
  await expect(timing).toContainText("Waiting");
  await expect(trigger).toBeEnabled();
  await trigger.click();
  await expect(timing).toContainText("Running");
  await select("Trigger source").selectOption("external");
  await select("Trigger edge").selectOption("falling");
  const ttl = button("External TTL");
  await expect.poll(() => saved.get("generator")?.settings.channels[1].sweep?.falling).toBe(true);
  const revision = saved.get("generator")!.revision;
  await ttl.click();
  await expect(ttl).toHaveAttribute("aria-pressed", "true");
  await expect(timing).toContainText("Waiting");
  await capture("sweep-trigger");
  await ttl.click();
  await expect(ttl).toHaveAttribute("aria-pressed", "false");
  await expect(timing).toContainText("Running");
  await button("Sync phase").click();
  await expect(timing).toContainText("Waiting");
  expect(events()).toEqual([{ trigger: { channel: 2 } }, { trigger: { channel: 2 } },
    { external: { channel: 2, high: true } }, { external: { channel: 2, high: false } }]);
  expect(saved.get("generator")!.revision).toBe(revision);
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
});

test("finite bursts show whole cycles and idle level, and reject periods too short for internal timing", async ({ page }) =>
{
  const { button, field, edit, select, timing, panel, wave, capture, reject } = await placed(page);
  await button("Burst").click();
  await expect(select("Burst type")).toHaveValue("finite");
  await expect(select("Trigger source")).toHaveValue("internal");
  await expect(field("Burst cycles")).toHaveValue("1");
  await expect(field("Burst period")).toHaveValue("10 ms");
  await reject("Burst cycles", "1.5");
  await edit("Burst cycles", "2");
  await reject("Burst period", "2 ms");
  await edit("Burst period", "8 ms");
  await select("Idle level").selectOption("bottom");
  await button("Output 1").click();
  await expect(timing).toContainText("Running");
  await expect(panel).toContainText("Preview · 4 ms");
  const samples = await trace(panel);
  for (const [i, y] of [0, 1, 0, -1, 0, 1, 0, -1].entries()) { expect(samples[i * 16]).toBeCloseTo(y, 3); }
  expect(samples[128]).toBeCloseTo(0, 3);
  expect(samples.slice(129).every(value => value === -1)).toBe(true);
  await capture("burst-n");
  await select("Trigger source").selectOption("manual");
  await expect(field("Burst period")).toHaveCount(0);
  await expect(timing).toContainText("Waiting");
  await button("Trigger").click();
  await expect(timing).toContainText("Running");
  await button("Reset").click();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "false");
  await expect(button("Trigger")).toBeDisabled();
  expect(wave()).toMatchObject({ mode: "burst", burstPeriodSeconds: 0.008, burstCycles: 2, burst: { idle: "bottom" } });
});

test("infinite bursts require a trigger, show the programmed delay and reset independently of settings", async ({ page }) =>
{
  const { button, field, channel, select, edit, timing, reject, events, capture, source, panel } = await placed(page);
  await channel(2);
  await button("Burst").click();
  await select("Burst type").selectOption("infinite");
  await expect(select("Trigger source")).toHaveValue("manual");
  await expect(select("Trigger source").locator('option[value="internal"]')).toHaveJSProperty("disabled", true);
  await expect(field("Burst cycles")).toHaveCount(0);
  await expect(field("Burst period")).toHaveCount(0);
  await reject("Burst delay", "-1 ms");
  await edit("Burst delay", "1 ms");
  await select("Idle level").selectOption("point");
  await reject("Idle point", "16384");
  await edit("Idle point", "4096");
  await button("Output 2").click();
  await expect(timing).toContainText("Waiting");
  await button("Trigger").click();
  await expect(timing).toContainText("Delay");
  await expect(button("Trigger")).toBeDisabled();
  await expect(panel).toContainText("Preview · 5 ms");
  const samples = await trace(panel);
  expect(samples[0]).toBeCloseTo(1, 3);
  // A later status includes the carrier after its delay.
  Object.assign(source().timing![1], { state: "running", frequencyHz: 1000 });
  await button("Output 1").click();
  await expect(timing).toContainText("Running");
  await capture("burst-infinite");
  await button("Reset").click();
  for (const i of [1, 2]) { await expect(button("Output " + i)).toHaveAttribute("aria-pressed", "false"); }
  await expect(field("Idle point")).toHaveValue("4096");
  await expect(timing).toContainText("Off");
  await select("Trigger source").selectOption("external");
  const ttl = button("External TTL");
  await expect(ttl).toBeDisabled();
  await button("Output 2").click();
  await ttl.click();
  await expect(timing).toContainText("Delay");
  expect(events()).toEqual([{ trigger: { channel: 2 } }, { external: { channel: 2, high: true } }]);
});

test("opposite gate polarities switch on the simulated TTL level and noise permits only gated bursts", async ({ page }) =>
{
  const { button, select, field, edit, timing, capture, wave, events } = await placed(page);
  await button("Burst").click();
  await edit("Burst delay", "1 ms");
  await select("Burst type").selectOption("gated");
  await expect(select("Trigger source")).toBeDisabled();
  await expect(select("Trigger source")).toHaveValue("external");
  await expect(select("Gate polarity")).toHaveValue("high");
  await expect(field("Burst delay")).toHaveCount(0);
  await expect(select("Trigger edge")).toHaveCount(0);
  await expect.poll(() => wave().burst?.delaySeconds).toBe(0);
  await button("Output 1").click();
  await expect(timing).toContainText("Waiting");
  const ttl = button("External TTL");
  await ttl.click();
  await expect(timing).toContainText("Running");
  await ttl.click();
  await expect(timing).toContainText("Finishing");
  await select("Gate polarity").selectOption("low");
  await expect(timing).toContainText("Running");
  await expect(ttl).toHaveAttribute("aria-pressed", "false");
  await capture("burst-gate");
  await ttl.click();
  await expect(timing).toContainText("Finishing");
  await button("Output 1").click();
  await expect(timing).toContainText("Off");
  await expect(ttl).toHaveAttribute("aria-pressed", "false");
  await button("Noise").click();
  await expect(select("Burst type")).toHaveValue("gated");
  await expect(select("Burst type")).toBeDisabled();
  await button("Output 1").click();
  await expect(timing).toContainText("Running");
  await ttl.click();
  await expect(timing).toContainText("Waiting");
  expect(events()).toEqual([true, false, true, true].map(high => ({ external: { channel: 1, high } })));
});

test("reselecting a legacy periodic burst preserves its old count while new entries obey the internal limit", async ({ page }) =>
{
  const legacy = sine(1);
  delete legacy.burst;
  delete legacy.sweep;
  legacy.mode = "burst";
  legacy.frequencyHz = 1e6;
  legacy.burstCycles = 750000;
  legacy.burstPeriodSeconds = 1;
  const { button, field, select, wave, edit, saved } = await placedGenerator(page, { channels: [legacy, sine(2)] });
  await expect(select("Trigger source")).toHaveValue("internal");
  await expect(field("Burst cycles")).toHaveValue("750000");
  await button("Continuous").click();
  await button("Burst").click();
  await expect.poll(() => saved.get("generator")?.settings.channels[0]).toMatchObject({
    mode: "burst", burstCycles: 750000, burstPeriodSeconds: 1, burst: { kind: "finite", trigger: "internal" },
  });
  await edit("Burst cycles", "500001");
  await expect(field("Burst cycles")).toHaveAttribute("aria-invalid", "true");
  await field("Burst cycles").press("Escape");
  expect(wave().burstCycles).toBe(750000);
  await select("Trigger source").selectOption("manual");
  const internal = select("Trigger source").locator('option[value="internal"]');
  await expect(internal).toHaveJSProperty("disabled", true);
  await edit("Burst cycles", "500000");
  await expect(internal).toHaveJSProperty("disabled", false);
  await select("Trigger source").selectOption("internal");
  await expect(field("Burst period")).toHaveValue("1 s");
});
