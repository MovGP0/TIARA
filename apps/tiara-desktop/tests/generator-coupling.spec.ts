import { expect, test, type Page } from "@playwright/test";
import { delayEntry, placedGenerator } from "./fixtures/generator";
import type { Axis } from "../src/instruments/generatorTypes";

async function linked(page: Page)
{
  const generator = await placedGenerator(page);
  const { button, calls, panel, select } = generator;
  const links = button("Channel links");
  await expect(links).toHaveAttribute("aria-expanded", "false");
  await expect(select("Track")).toHaveCount(0);
  await links.click();
  await expect(links).toHaveAttribute("aria-expanded", "true");
  const couple = (axis: Axis) => panel.getByRole("checkbox", { name: "Couple " + axis, exact: true });
  const commands = () => calls.flatMap(c => c.type === "generator" && typeof c.control === "object" ? [c.control] : []);
  return { ...generator, couple, links, commands, track: select("Track"),
    summary: panel.getByLabel("Channel relationship", { exact: true }),
    forward: button("Copy CH1 to CH2"), reverse: button("Copy CH2 to CH1") };
}

test("signed deviations lock independently and propagate either channel's edits to the saved settings", async ({ page }) =>
{
  const { button, field, edit, couple, select, channel, summary, track, forward, reverse, commands, saved, wave, capture } = await linked(page);
  await expect(summary).toHaveText("Independent");
  for (const [axis, label, value] of [
    ["frequency", "Frequency", "500 Hz"], ["amplitude", "Amplitude", "-250 mV"], ["phase", "Phase", "-30"],
  ] as const)
  {
    await edit(label + " deviation", value);
    await couple(axis).check();
    await expect(select(label + " relation")).toBeDisabled();
    await expect(field(label + " deviation")).toBeDisabled();
  }
  await expect(summary).toHaveText("Coupled · Frequency, Amplitude, Phase");
  await expect(track).toBeDisabled();
  await expect(forward).toBeDisabled();
  await expect(reverse).toBeDisabled();
  await expect.poll(() => wave(2)).toMatchObject({ frequencyHz: 1500, amplitudeVpp: 0.75, phaseDegrees: -30 });
  await edit("Frequency", "2 kHz");
  await edit("Amplitude (Vpp)", "2 V");
  await edit("Phase", "60");
  await button("Output 1").click();
  await button("Output 2").click();
  await channel(2);
  await expect(field("Frequency")).toHaveValue("2.5 kHz");
  await expect(field("Amplitude (Vpp)")).toHaveValue("1.75 V");
  await expect(field("Phase")).toHaveValue("30 °");
  await capture("coupling-deviation");

  await edit("Period", "1 ms");
  await edit("Amplitude (Vpp)", "1.25 V");
  await edit("Phase", "-60");
  await expect.poll(() => saved.get("generator")?.settings.channels).toMatchObject([
    { frequencyHz: 500, amplitudeVpp: 1.5, phaseDegrees: -30 },
    { frequencyHz: 1000, amplitudeVpp: 1.25, phaseDegrees: -60 },
  ]);
  const settings = commands().flatMap(c => "settings" in c ? [c.settings] : []);
  // No speculative CH1 change in the request. The host resolves the partner.
  expect(settings.at(-1)?.channels.map(w => w.phaseDegrees)).toEqual([60, -60]);
  expect(settings.at(-1)?.coupling?.phase).toEqual({ enabled: true, kind: "deviation", value: -30 });
  await channel(1);
  await expect(field("Frequency")).toHaveValue("500 Hz");
  await expect(field("Phase")).toHaveValue("-30 °");
  await couple("phase").uncheck();
  await expect(field("Phase deviation")).toBeEnabled();
  await edit("Phase", "0");
  await expect.poll(() => wave().phaseDegrees).toBe(0);
  expect(wave(2).phaseDegrees).toBe(-60);
  await expect(track).toBeDisabled();
  await couple("amplitude").uncheck();
  await couple("frequency").uncheck();
  await expect(summary).toHaveText("Independent");
  await expect(track).toBeEnabled();
  await expect(forward).toBeEnabled();
});

test("positive ratios accept fractions and display both clamped values at amplitude and frequency limits", async ({ page }) =>
{
  const { panel, field, button, select, edit, commands, couple, wave, channel, capture, saved } = await linked(page);
  await select("Frequency relation").selectOption("ratio");
  await expect(field("Frequency ratio")).toHaveValue("1");
  for (const invalid of ["0", "-2", "1e999"])
  {
    await edit("Frequency ratio", invalid);
    await expect(field("Frequency ratio")).toHaveAttribute("aria-invalid", "true");
    await expect(couple("frequency")).toBeDisabled();
    await field("Frequency ratio").press("Escape");
  }
  await edit("Frequency ratio", "2");
  await couple("frequency").check();
  await select("Amplitude relation").selectOption("ratio");
  await edit("Amplitude ratio", "0.5");
  await couple("amplitude").check();
  await select("Phase relation").selectOption("ratio");
  await edit("Phase ratio", "1.5");
  await couple("phase").check();
  await edit("Phase", "30");
  await edit("Amplitude (Vpp)", "4 V");
  await button("Output 1").click();
  await button("Output 2").click();
  await expect.poll(() => wave(2)).toMatchObject({ frequencyHz: 2000, amplitudeVpp: 2, phaseDegrees: 45 });
  expect(commands().flatMap(c => "couple" in c && c.couple.relation.enabled ? [c.couple] : [])).toEqual([
    { axis: "frequency", relation: { enabled: true, kind: "ratio", value: 2 } },
    { axis: "amplitude", relation: { enabled: true, kind: "ratio", value: 0.5 } },
    { axis: "phase", relation: { enabled: true, kind: "ratio", value: 1.5 } },
  ]);
  await capture("coupling-ratio");
  await edit("Frequency", "20 MHz");
  await expect(field("Frequency")).toHaveValue("12.5 MHz");
  await channel(2);
  await expect(field("Frequency")).toHaveValue("25 MHz");
  await edit("Amplitude (Vpp)", "12 V");
  await expect(field("Amplitude (Vpp)")).toHaveValue("10 V");
  await expect.poll(() => saved.get("generator")?.settings.channels.map(w => w.amplitudeVpp)).toEqual([20, 10]);
  await channel(1);
  await expect(field("Amplitude (Vpp)")).toHaveValue("20 V");
  await page.setViewportSize({ width: 360, height: 740 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("enabling a relation on blur uses its pending value before the first acknowledgement", async ({ page }) =>
{
  const { couple, field, select, saved, commands } = await linked(page);
  await select("Frequency relation").selectOption("ratio");
  await expect.poll(() => saved.get("generator")?.settings.coupling?.frequency.kind).toBe("ratio");
  const { waiting, release } = await delayEntry(page, "couple");
  try
  {
    await field("Frequency ratio").fill("2.5");
    await couple("frequency").check();
    await expect.poll(waiting).toBe(true);
    await expect(field("Frequency ratio")).toHaveValue("2.5");
  }
  finally { release(); }
  await expect.poll(() => saved.get("generator")?.settings.channels[1].frequencyHz).toBe(2500);
  expect(commands().flatMap(c => "couple" in c ? [c.couple.relation] : []).slice(-2)).toEqual([
    { enabled: false, kind: "ratio", value: 2.5 }, { enabled: true, kind: "ratio", value: 2.5 },
  ]);
});

test("a delayed coupled edit cannot mask a deliberate return to the last displayed partner frequency", async ({ page }) =>
{
  const { couple, field, edit, select, channel, saved, commands } = await linked(page);
  await select("Frequency relation").selectOption("ratio");
  await edit("Frequency ratio", "2");
  await couple("frequency").check();
  await expect.poll(() => saved.get("generator")?.settings.channels[1].frequencyHz).toBe(2000);
  const { waiting, release } = await delayEntry(page, "settings");
  try
  {
    await edit("Frequency", "2 kHz");
    await expect.poll(waiting).toBe(true);
    await channel(2);
    await expect(field("Frequency")).toHaveValue("2 kHz");
    await edit("Frequency", "2 kHz");
  }
  finally { release(); }
  await expect.poll(() => commands().flatMap(c => "settings" in c ? [c.settings.channels.map(w => w.frequencyHz)] : []))
    .toEqual([[2000, 2000], [2000, 2000]]);
  await expect.poll(() => saved.get("generator")?.settings.channels.map(w => w.frequencyHz)).toEqual([1000, 2000]);
  await channel(1);
  await expect(field("Frequency")).toHaveValue("1 kHz");
});

test("unsupported carriers and impossible links cannot displace the acknowledged independent settings", async ({ page }) =>
{
  const { couple, button, channel, panel, select, edit, wave, summary, field } = await linked(page);
  await channel(2);
  await button("Noise").click();
  await channel(1);
  await expect(couple("frequency")).toBeDisabled();
  await channel(2);
  await button("Arbitrary").click();
  await select("Arbitrary timing").selectOption("sampleRate");
  await expect(couple("amplitude")).toBeDisabled();
  await select("Arbitrary timing").selectOption("frequency");
  await button("Sine").click();
  await edit("Amplitude deviation", "21 V");
  await couple("amplitude").click();
  await expect(panel.getByRole("alert")).toContainText("No values meet this relation");
  await expect(couple("amplitude")).not.toBeChecked();
  await expect(summary).toHaveText("Independent");
  expect([wave().amplitudeVpp, wave(2).amplitudeVpp]).toEqual([1, 1]);
  await edit("Amplitude deviation", "250 mV");
  await couple("amplitude").check();
  await expect(field("Amplitude (Vpp)")).toHaveValue("1.25 V");
  await expect(panel.getByRole("alert")).toHaveCount(0);
  for (const mode of ["Noise", "DC", "Pulse", "Harmonic", "Burst", "Sweep", "Modulation"])
  { await expect(button(mode)).toBeDisabled(); }
  await button("Arbitrary").click();
  await expect(select("Arbitrary timing").locator('option[value="sampleRate"]')).toHaveJSProperty("disabled", true);
});

test("copy in either direction transfers waveform samples and levels without switching any output", async ({ page }) =>
{
  const { button, panel, field, edit, channel, forward, reverse, commands, wave, saved, capture } = await linked(page);
  await button("Arbitrary").click();
  await field("Arbitrary samples").fill("-1 0 1 0 0 0 0 0");
  await button("Apply samples").click();
  await edit("Frequency", "2 kHz");
  await edit("Offset", "250 mV");
  await button("Output 1").click();
  await forward.click();
  await expect.poll(() => wave(2)).toEqual(wave(1));
  await channel(2);
  await expect(field("Frequency")).toHaveValue("2 kHz");
  await expect(field("Offset")).toHaveValue("250 mV");
  await expect(field("RMS voltage")).toHaveValue("204.12415 mV");
  await expect(field("Arbitrary samples")).toHaveValue("-1, 0, 1, 0, 0, 0, 0, 0");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "false");
  await capture("copy");
  await edit("Frequency", "4 kHz");
  await expect.poll(() => wave(2).frequencyHz).toBe(4000);
  expect(wave().frequencyHz).toBe(2000);
  await reverse.click();
  await expect.poll(() => saved.get("generator")?.settings.channels.map(w => w.frequencyHz)).toEqual([4000, 4000]);
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "false");
  expect(commands().flatMap(c => "copy" in c ? [c.copy.from] : [])).toEqual([1, 2]);
  await expect(panel.getByRole("alert")).toHaveCount(0);
});

test("normal and inverted tracking use CH1 and preserve both switches, connected leads and the DC offset", async ({ page }) =>
{
  const { button, panel, track, summary, channel, field, edit, wave, forward, reverse, couple, capture, saved } = await linked(page);
  await edit("Amplitude (Vpp)", "2 V");
  await edit("Offset", "250 mV");
  await button("Output 1").click();
  await channel(2);
  await edit("Frequency", "5 kHz");
  await track.selectOption("normal");
  await expect(summary).toHaveText("Track · CH2 follows CH1");
  await expect(panel.getByRole("tab", { name: "CH2", exact: true })).toHaveCount(0);
  await expect(panel.getByRole("tab", { name: "CH1", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(field("Frequency")).toHaveValue("1 kHz");
  await expect(couple("frequency")).toBeDisabled();
  await expect(forward).toBeDisabled();
  await expect(reverse).toBeDisabled();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "false");
  await button("Output 2").click();
  await edit("Frequency", "2 kHz");
  await expect.poll(() => wave(2).frequencyHz).toBe(2000);
  const path = (channel: number) => panel.locator('polyline[data-channel="ch' + channel + '"]');
  await expect(path(2)).toBeVisible();
  expect(await path(2).getAttribute("points")).toBe(await path(1).getAttribute("points"));
  for (const name of ["CH1+", "CH1-", "CH2+", "CH2-"]) { await expect(panel).toContainText(name + " · Connected"); }
  await capture("track-normal");
  await track.selectOption("invert");
  await expect(summary).toHaveText("Track · CH2 inverted");
  const points = (channel: number) => path(channel).evaluate(el =>
    Array.from((el as SVGPolylineElement).points, point => point.y));
  const first = await points(1);
  const second = await points(2);
  expect(first[0]).toBeLessThan(56);
  expect(second[0]).toBeGreaterThan(56);
  expect(second).toHaveLength(first.length);
  for (let i = 0; i < first.length; i++) { expect(second[i] + first[i]).toBeCloseTo(112, 3); }
  await capture("track-invert");
  await button("Output 1").click();
  await track.selectOption("off");
  await expect(summary).toHaveText("Independent");
  await expect.poll(() => saved.get("generator")?.settings.track).toBe("off");
  await channel(2);
  await expect(field("Offset")).toHaveValue("250 mV");
  await expect(field("Frequency")).toHaveValue("2 kHz");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "false");
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "true");
});

test("tracking permits manual and external triggering via CH1 while only the follower is enabled", async ({ page }) =>
{
  const { panel, button, track, select, commands } = await linked(page);
  await button("Burst").click();
  await select("Trigger source").selectOption("manual");
  await track.selectOption("normal");
  const timing = panel.getByRole("region", { name: "Generator timing" });
  await expect(button("Trigger")).toBeDisabled();
  await button("Output 2").click();
  await expect(timing).toContainText("Waiting");
  await button("Trigger").click();
  await expect(timing).toContainText("Running");
  await select("Trigger source").selectOption("external");
  await expect(timing).toContainText("Waiting");
  await button("External TTL").click();
  await expect(timing).toContainText("Running");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "false");
  expect(commands().filter(c => "trigger" in c || "external" in c)).toEqual([
    { trigger: { channel: 1 } }, { external: { channel: 1, high: true } },
  ]);
});
