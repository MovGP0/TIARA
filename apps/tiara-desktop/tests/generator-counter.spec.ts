import { expect, test, type Page } from "@playwright/test";
import { delayEntry, placedGenerator } from "./fixtures/generator";

async function counter(page: Page, wiring: "connected" | "open" | "legacy" = "connected")
{
  const generator = await placedGenerator(page, undefined, wiring);
  const { panel, button, calls } = generator;
  const region = panel.getByRole("region", { name: "Input counter" });
  const readout = (name: string) => region.getByLabel(name, { exact: true });
  const checkbox = (name: string) => region.getByRole("checkbox", { name, exact: true });
  const actions = () => calls.flatMap(c => c.type === "generator" && typeof c.control === "object" &&
    "counter" in c.control ? [c.control.counter] : []);
  const acquisitions = () => calls.filter(c => c.type === "acquire").map(c => c.instance);
  const toggle = button("Counter");
  const state = readout("Counter state");
  const reading = readout("Counter reading");
  const gate = readout("Counter gate");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(state).toHaveText("Off");
  await expect(readout("Counter input")).toHaveText(wiring === "connected" ? "Connected" : "Disconnected");
  return { ...generator, region, readout, checkbox, actions, acquisitions, toggle, state, reading, gate };
}

test("a placed counter reads all five pulse quantities on its own terminals with independent generator outputs", async ({ page }) =>
{
  const { panel, button, toggle, select, state, reading, gate, actions, acquisitions, pulse, capture, wave, calls, saved } =
    await counter(page);
  const ports = calls.find(c => c.type === "addGenerator")?.channels;
  expect(ports?.[2]).toEqual({ number: 3, port: { type: "voltage", leads: ["CNT+", "CNT-"].map(name =>
    ({ type: "pin", value: { part: 1, name } })) } });
  await button("Output 1").click();
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-pressed", "true");
  await expect(state).toHaveText("Run");
  await expect(reading).toHaveText("—");
  await expect(gate).toHaveText("1.31 ms");
  await expect(select("Counter coupling")).toHaveValue("ac");
  await expect(select("Statistics display")).toBeDisabled();
  await expect(button("Clear")).toBeDisabled();
  await expect.poll(() => acquisitions().length).toBeGreaterThan(0);
  pulse(4000);
  await expect(reading).toHaveText("4 kHz");
  await capture("counter");
  await button("Stop").click();
  await expect(state).toHaveText("Stop");
  await expect(button("Stop")).toBeDisabled();
  await expect(reading).toHaveText("4 kHz");
  const stopped = acquisitions().length;
  for (const [measure, value] of [
    ["period", "250 µs"], ["duty", "25 %"], ["positiveWidth", "62.5 µs"], ["negativeWidth", "187.5 µs"],
  ])
  {
    await select("Counter measure").selectOption(measure);
    await expect(reading).toHaveText(value);
  }
  await expect.poll(() => saved.get("generator")?.settings.counter?.measure).toBe("negativeWidth");
  expect(acquisitions()).toEqual(Array(stopped).fill("1"));
  expect(wave().frequencyHz).toBe(1000);
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "false");
  await toggle.click();
  await expect(state).toHaveText("Off");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(toggle).toHaveAttribute("aria-pressed", "false");
  expect(actions()).toEqual(["run", "stop", "off"]);
  await expect(panel.getByRole("alert")).toHaveCount(0);
});

test("Single finishes one gate, holds the result, and clears a previous value for an incomplete pulse", async ({ page }) =>
{
  const { toggle, button, state, region, reading, edit, wave, pulse, actions, acquisitions } = await counter(page);
  await toggle.click();
  await button("Single").click();
  await expect(state).toHaveText("Single");
  pulse(8000);
  await expect(state).toHaveText("Stop");
  await expect(reading).toHaveText("8 kHz");
  const stopped = acquisitions().length;
  await edit("Frequency", "3 kHz");
  await button("Output 2").click();
  await expect.poll(() => wave().frequencyHz).toBe(3000);
  await expect(reading).toHaveText("8 kHz");
  expect(acquisitions()).toHaveLength(stopped);
  await button("Single").click();
  await expect(state).toHaveText("Single");
  pulse(null);
  await expect(state).toHaveText("Stop");
  await expect(reading).toHaveText("—");
  await expect(region).toContainText("No complete measurement");
  await button("Run").click();
  pulse(4000);
  await expect(reading).toHaveText("4 kHz");
  await expect(state).toHaveText("Run");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "true");
  expect(actions()).toEqual(["run", "single", "single", "run"]);
});

test("counter gate presets, automatic timing and signed trigger settings round-trip without saving live readings", async ({ page }) =>
{
  const { toggle, field, select, edit, checkbox, button, gate, reading, pulse, capture, saved, source } = await counter(page);
  await toggle.click();
  const choice = select("Gate time");
  await expect(choice).toHaveValue("0.00131");
  for (const [value, shown] of [
    ["0.01048", "10.48 ms"], ["0.1667", "166.7 ms"], ["1.342", "1.342 s"], ["10.73", "10.73 s"],
  ])
  {
    await choice.selectOption(value);
    await expect(gate).toHaveText(shown);
  }
  await choice.selectOption("auto");
  await expect(gate).toHaveText("Auto · 1.31 ms");
  pulse(1000);
  await expect(gate).toHaveText("Auto · 10.48 ms");
  await expect(reading).toHaveText("1 kHz");
  await choice.selectOption("custom");
  for (const [name, invalid] of [
    ["Custom gate", "999 us"], ["Custom gate", "101 s"], ["Trigger level", "-2.51 V"],
    ["Trigger level", "2.51 V"], ["Trigger sensitivity", "-1 %"], ["Trigger sensitivity", "101 %"],
  ])
  {
    await edit(name, invalid);
    await expect(field(name)).toHaveAttribute("aria-invalid", "true");
    await field(name).press("Escape");
  }
  for (const [value, shown] of [["1 ms", "1 ms"], ["100 s", "100 s"], ["25 ms", "25 ms"]])
  {
    await edit("Custom gate", value);
    await expect(gate).toHaveText(shown);
  }
  await expect(reading).toHaveText("—");
  await select("Counter coupling").selectOption("dc");
  await edit("Trigger level", "-2.5 V");
  await expect.poll(() => source().settings.counter?.levelVolts).toBe(-2.5);
  await edit("Trigger level", "500 mV");
  await edit("Trigger sensitivity", "60 %");
  await checkbox("HF suppression").check();
  await expect.poll(() => saved.get("generator")?.settings.counter).toEqual({
    gateSeconds: 0.025, measure: "frequency", coupling: "dc", levelVolts: 0.5,
    sensitivityPercent: 60, hfSuppression: true, statistics: false, display: "digital",
  });
  const revision = saved.get("generator")!.revision;
  pulse(4000);
  await expect(reading).toHaveText("4 kHz");
  await capture("counter-gate");
  await button("Stop").click();
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-pressed", "false");
  expect(saved.get("generator")!.revision).toBe(revision);
  await toggle.click();
  await expect(choice).toHaveValue("custom");
  await expect(field("Trigger level")).toHaveValue("500 mV");
  await expect(reading).toHaveText("—");
});

test("counter statistics use the selected unit, preserve history across displays, and clear independently", async ({ page }) =>
{
  const { panel, toggle, select, checkbox, button, state, reading, readout, pulse, capture, saved } = await counter(page);
  await toggle.click();
  await select("Gate time").selectOption("0.01048");
  await checkbox("Statistics").check();
  await expect(readout("Count")).toHaveText("0");
  const frequencies = [1000, 2000, 4000, 3000, 2000, 1000, 3000, 4000];
  pulse(...frequencies);
  await expect(readout("Count")).toHaveText("8");
  await expect(readout("Minimum")).toHaveText("1 kHz");
  await expect(readout("Maximum")).toHaveText("4 kHz");
  await expect(readout("Mean")).toHaveText("2.5 kHz");
  await expect(readout("Standard deviation")).toHaveText(Math.sqrt(1.25).toPrecision(6) + " kHz");
  await capture("counter-statistics");
  await select("Statistics display").selectOption("curve");
  const trend = panel.getByRole("img", { name: "Counter trend" });
  await expect(trend).toBeVisible();
  const heights = await trend.locator("polyline").evaluate(line =>
    Array.from((line as SVGPolylineElement).points, point => point.y));
  // Map the vertical coordinates back to their fraction of the displayed span.
  const extent = Math.max(...heights) - Math.min(...heights);
  expect(heights).toHaveLength(frequencies.length);
  for (const [i, hz] of frequencies.entries())
  { expect((Math.max(...heights) - heights[i]) / extent).toBeCloseTo((hz - 1000) / 3000, 5); }
  await capture("counter-curve");
  await button("Clear").click();
  await expect(state).toHaveText("Run");
  await expect(reading).toHaveText("4 kHz");
  await expect(readout("Count")).toHaveText("0");
  await expect(readout("Mean")).toHaveText("—");
  await expect(trend).toHaveCount(0);
  pulse(2000);
  await expect(trend.locator("circle")).toHaveCount(1);
  await select("Counter measure").selectOption("positiveWidth");
  await expect(reading).toHaveText("125 µs");
  await expect(readout("Count")).toHaveText("0");
  pulse(2000, 4000);
  await expect(readout("Count")).toHaveText("2");
  await expect(readout("Mean")).toHaveText("93.75 µs");
  await expect(readout("Standard deviation")).toHaveText("31.25 µs");
  await button("Stop").click();
  await expect(state).toHaveText("Stop");
  await expect(readout("Count")).toHaveText("2");
  await expect.poll(() => saved.get("generator")?.settings.counter).toMatchObject({
    statistics: true, display: "curve", measure: "positiveWidth",
  });
  await page.setViewportSize({ width: 360, height: 740 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("closing the counter before Run is acknowledged still turns the input off", async ({ page }) =>
{
  const { toggle, state, actions, source, button } = await counter(page);
  const { waiting, release } = await delayEntry(page, "counter");
  try
  {
    await toggle.click();
    await expect.poll(waiting).toBe(true);
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
  }
  finally { release(); }
  await expect.poll(actions).toEqual(["run", "off"]);
  await button("Output 1").click();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(state).toHaveText("Off");
  expect(source().counter?.state).toBe("off");
});

test("pending counter changes retain the old metric until acknowledgement and merge the next edit", async ({ page }) =>
{
  const { toggle, button, select, checkbox, state, reading, pulse, saved, calls } = await counter(page);
  await toggle.click();
  pulse(4000);
  await expect(reading).toHaveText("4 kHz");
  await button("Stop").click();
  await expect(state).toHaveText("Stop");
  const { waiting, release } = await delayEntry(page, "counterSettings");
  try
  {
    await select("Counter measure").selectOption("duty");
    await expect.poll(waiting).toBe(true);
    await expect(reading).toHaveText("4 kHz");
    await checkbox("Statistics").check();
  }
  finally { release(); }
  await expect(reading).toHaveText("25 %");
  await expect.poll(() => saved.get("generator")?.settings.counter).toMatchObject({ measure: "duty", statistics: true });
  expect(calls.flatMap(c => c.type === "generator" && typeof c.control === "object" && "counterSettings" in c.control ?
    [c.control.counterSettings] : [])).toMatchObject([
    { measure: "duty", statistics: false }, { measure: "duty", statistics: true },
  ]);
});

for (const wiring of ["open", "legacy"] as const)
{
  test("a generator with " + (wiring === "open" ? "one open counter lead" : "four legacy pins") +
    " keeps both outputs usable without acquiring", async ({ page }) =>
  {
    const { toggle, region, reading, actions, acquisitions, button, calls, panel, channel, field } = await counter(page, wiring);
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expect(toggle).toHaveAttribute("aria-pressed", "false");
    await expect(region).toContainText(wiring === "open" ? "Connect both counter leads" : "no counter terminals");
    await expect(reading).toHaveText("—");
    await expect(button("Run")).toBeDisabled();
    await expect(button("Single")).toBeDisabled();
    await expect(page.locator('[data-part-id="1"] .pin')).toHaveCount(wiring === "open" ? 6 : 4);
    expect(calls.find(c => c.type === "addGenerator")?.channels.map(c => c.number)).toEqual([1, 2]);
    for (const n of [1, 2])
    {
      await channel(n);
      await expect(field("Frequency")).toHaveValue("1 kHz");
      await button("Output " + n).click();
      await expect(button("Output " + n)).toHaveAttribute("aria-pressed", "true");
    }
    await expect(panel.getByRole("alert")).toHaveCount(0);
    expect(actions()).toEqual([]);
    expect(acquisitions()).toEqual([]);
  });
}
