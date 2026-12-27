import { expect, test, type Page } from "@playwright/test";
import { delayEntry, placedGenerator } from "./fixtures/generator";

async function sync(page: Page, wiring?: "legacy" | "counter" | "partialSync")
{
  const generator = await placedGenerator(page, undefined, wiring);
  const { panel, button, calls } = generator;
  const region = panel.getByRole("region", { name: "Sync outputs" });
  const state = (n: number) => region.getByLabel("CH" + n + " sync state", { exact: true });
  const enable = (n: number) => region.getByRole("checkbox", { name: "Enable CH" + n + " sync" });
  const changes = () => calls.flatMap(c => c.type === "generator" && typeof c.control === "object" &&
    "syncOutput" in c.control ? [c.control.syncOutput] : []);
  await button("CH1 sync").click();
  await expect(button("CH1 sync")).toHaveAttribute("aria-expanded", "true");
  return { ...generator, region, state, enable, changes };
}

test("both auxiliary pairs follow their own output and polarity independently of phase sync", async ({ page }) =>
{
  const { button, calls, state, region, enable, changes, edit, select, field, saved, capture, source, panel } = await sync(page);
  await expect(page.locator('[data-part-id="1"] .pin')).toHaveCount(10);
  await expect(region).toContainText("SY1+ · Connected");
  await expect(region).toContainText("SY1- · Connected");
  await expect(enable(1)).toBeChecked();
  await expect(select("CH1 sync polarity")).toHaveValue("normal");
  await expect(state(1)).toHaveText("Output off");
  await button("Output 1").click();
  await expect(state(1)).toHaveText("Driving");
  await expect(state(2)).toHaveText("Output off");
  await select("CH1 sync polarity").selectOption("invert");
  await edit("CH1 sync delay", "125 us");
  const first = { enabled: true, inverted: true, delaySeconds: 0.000125 };
  const second = { enabled: true, inverted: false, delaySeconds: 0 };
  await expect.poll(() => saved.get("generator")?.settings.syncOutputs).toEqual([first, second]);
  await expect(field("CH1 sync delay")).toHaveValue("125 µs");
  await capture("sync-delay");
  await button("CH2 sync").click();
  await expect(button("CH1 sync")).toHaveAttribute("aria-expanded", "false");
  await expect(region).toContainText("SY2+ · Connected");
  await enable(2).uncheck();
  await button("Output 2").click();
  await expect(state(2)).toHaveText("Logic low");
  await expect(state(1)).toHaveText("Driving");
  await expect(region).toContainText("holds the line low");
  await capture("sync-disabled");
  const off = { ...second, enabled: false };
  await expect.poll(() => saved.get("generator")?.settings.syncOutputs).toEqual([first, off]);
  const revision = saved.get("generator")!.revision;
  await button("Sync phase").click();
  await expect.poll(() => calls.some(a => a.type === "generator" && a.control === "sync")).toBe(true);
  await button("Output 1").click();
  await expect(state(1)).toHaveText("Output off");
  await expect(state(2)).toHaveText("Logic low");
  expect(source().enabled).toEqual([false, true]);
  expect(source().settings.syncOutputs).toEqual([first, off]);
  expect(saved.get("generator")!.revision).toBe(revision);
  expect(changes()).toEqual([
    { channel: 1, output: { ...first, delaySeconds: 0 } },
    { channel: 1, output: first }, { channel: 2, output: off },
  ]);
  await page.setViewportSize({ width: 360, height: 740 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("sync changes queued behind a delay edit preserve each acknowledged field and the selected output", async ({ page }) =>
{
  const { button, field, changes, saved, enable, select, state } = await sync(page);
  const { waiting, release } = await delayEntry(page, "syncOutput");
  try
  {
    await field("CH1 sync delay").fill("250 us");
    await select("CH1 sync polarity").focus();
    await expect.poll(waiting).toBe(true);
    await select("CH1 sync polarity").selectOption("invert");
    await button("CH2 sync").click();
    await enable(2).uncheck();
    await button("Output 2").click();
  }
  finally { release(); }
  await expect(state(2)).toHaveText("Logic low");
  const first = { enabled: true, inverted: true, delaySeconds: 0.00025 };
  const second = { enabled: false, inverted: false, delaySeconds: 0 };
  expect(changes()).toEqual([
    { channel: 1, output: { ...first, inverted: false } },
    { channel: 1, output: first }, { channel: 2, output: second },
  ]);
  await expect.poll(() => saved.get("generator")?.settings.syncOutputs).toEqual([first, second]);
});

test("delay accepts zero to one period including point-clocked samples and resets after a shorter carrier", async ({ page }) =>
{
  const { button, region, changes, edit, field, select, saved } = await sync(page);
  const delay = field("CH1 sync delay");
  const entry = async (value: string, seconds: number) =>
  {
    await edit("CH1 sync delay", value);
    await expect.poll(() => saved.get("generator")?.settings.syncOutputs?.[0].delaySeconds).toBe(seconds);
  };
  const reject = async (value: string) =>
  {
    const sent = changes().length;
    await edit("CH1 sync delay", value);
    await expect(delay).toHaveAttribute("aria-invalid", "true");
    await delay.press("Escape");
    expect(changes()).toHaveLength(sent);
  };
  await reject("-1 ns");
  await reject("1001 us");
  await entry("1 ms", 0.001);
  await entry("0 s", 0);
  await entry("750 us", 0.00075);
  await edit("Frequency", "2 kHz");
  await expect(region).toContainText("Maximum delay 500 µs");
  await expect.poll(() => saved.get("generator")?.settings.syncOutputs?.[0].delaySeconds).toBe(0);
  await button("Arbitrary").click();
  await select("Arbitrary timing").selectOption("sampleRate");
  await edit("Sample rate", "32 kSa/s");
  await expect(region).toContainText("Maximum delay 250 µs");
  await reject("251 us");
  await entry("250 us", 0.00025);
});

test("sync follows carrier duty, modulation, sweep markers and bursts but refuses a conflicting input", async ({ page }) =>
{
  const { button, region, enable, state, select, field, edit, capture, panel, changes } = await sync(page);
  const delay = field("CH1 sync delay");
  const unavailable = async (why: string) =>
  {
    await expect(state(1)).toHaveText("Unavailable");
    await expect(enable(1)).toBeDisabled();
    await expect(select("CH1 sync polarity")).toBeDisabled();
    await expect(delay).toBeDisabled();
    await expect(region).toContainText(why);
  };
  await button("Output 1").click();
  for (const shape of ["DC", "Noise"])
  {
    await button(shape).click();
    await unavailable("DC and noise");
  }
  await button("Square").click();
  await edit("Frequency", "200 kHz");
  await edit("Duty", "25 %");
  await expect(region).toContainText("follows the carrier duty cycle");
  await edit("CH1 sync delay", "1 us");
  await expect(region).toContainText("50% duty cycle");
  await button("Modulation").click();
  await expect(region).toContainText("internal modulation rate");
  await expect(delay).toBeDisabled();
  await select("Modulation source").selectOption("external");
  await unavailable("External modulation");
  await button("Sine").click();
  await button("Sweep").click();
  await edit("Frequency", "1 kHz");
  await expect(region).toContainText("halfway through the full sweep");
  const sweep = panel.getByRole("region", { name: "Generator timing" });
  await expect(sweep).toContainText("halfway through the full sweep");
  await expect(region).toContainText("Falling edge.");
  await select("CH1 sync polarity").selectOption("invert");
  await expect(region).toContainText("Rising edge.");
  await select("CH1 sync polarity").selectOption("normal");
  await panel.getByRole("checkbox", { name: "Marker", exact: true }).check();
  await edit("Marker frequency", "1250 Hz");
  await expect(panel.getByLabel("Marker time", { exact: true })).toHaveText("250 ms");
  await expect(region).toContainText("switches at the sweep marker");
  await expect(sweep).toContainText("switches at the sweep marker");
  await expect(delay).toBeDisabled();
  await capture("sync-marker");
  await select("Trigger source").selectOption("external");
  await expect(sweep).toContainText("External triggering uses the sync connector as an input.");
  await expect(sweep).not.toContainText("Sync switches");
  await unavailable("External triggering");
  await button("Burst").click();
  await expect(region).toContainText("marks the active burst");
  await expect(delay).toBeDisabled();
  await select("Trigger source").selectOption("external");
  await unavailable("External triggering");
  await select("Burst type").selectOption("gated");
  await unavailable("Gated burst");
  await button("Continuous").click();
  await expect(state(1)).toHaveText("Driving");
  await expect(enable(1)).toBeChecked();
  expect(changes().map(change => change.output.inverted)).toEqual([false, true, false]);
});

test("the counter reserves CH2 sync through Stop and releases it on Off, including during tracking", async ({ page }) =>
{
  const { button, region, state, select, panel, enable, capture } = await sync(page);
  await button("Channel links").click();
  await select("Track").selectOption("normal");
  await expect(panel.getByRole("tab", { name: "CH2" })).toHaveCount(0);
  await button("Channel links").click();
  await button("Output 1").click();
  await button("Output 2").click();
  await button("CH2 sync").click();
  await expect(state(2)).toHaveText("Driving");
  await button("Counter").click();
  await expect(state(1)).toHaveText("Driving");
  await expect(state(2)).toHaveText("Unavailable");
  await expect(enable(2)).toBeDisabled();
  await expect(region).toContainText("Turn the counter off");
  await button("Stop").click();
  await expect(panel.getByLabel("Counter state")).toHaveText("Stop");
  await expect(state(2)).toHaveText("Unavailable");
  await capture("sync-counter");
  await button("Counter").click();
  await expect(state(2)).toHaveText("Driving");
  await expect(enable(2)).toBeChecked();
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "true");
});

for (const wiring of ["legacy", "counter", "partialSync"] as const)
{
  const pins = wiring === "legacy" ? 4 : wiring === "counter" ? 6 : 10;
  test("a " + pins + "-pin generator without a complete SY1 pair keeps its other terminals", async ({ page }) =>
  {
    const { button, state, region, enable, calls, panel, pulse } = await sync(page, wiring);
    await expect(page.locator('[data-part-id="1"] .pin')).toHaveCount(pins);
    const ports = calls.find(c => c.type === "addGenerator")?.channels;
    expect(ports?.map(c => c.number)).toEqual(pins === 4 ? [1, 2] : pins === 6 ? [1, 2, 3] : [1, 2, 3, 5]);
    for (const number of [1, 2])
    {
      await button("Output " + number).click();
      await expect(button("Output " + number)).toHaveAttribute("aria-pressed", "true");
    }
    await expect(state(1)).toHaveText("Disconnected");
    if (pins < 10)
    {
      await expect(region).toContainText("no sync terminals");
      await expect(enable(1)).toBeDisabled();
      await expect(state(2)).toHaveText("Disconnected");
    }
    else
    {
      await expect(region).toContainText("SY1- · Open");
      await expect(region).toContainText("Connect both SY1 terminals");
      await expect(state(2)).toHaveText("Driving");
    }
    if (pins === 6)
    {
      await button("Counter").click();
      pulse(2000);
      await expect(panel.getByLabel("Counter reading")).toHaveText("2 kHz");
      await button("Counter").click();
    }
    await expect(panel.getByRole("alert")).toHaveCount(0);
  });
}
