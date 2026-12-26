import { expect, test, type Locator } from "@playwright/test";
import { placedGenerator } from "./fixtures/generator";

async function trace(panel: Locator)
{
  return panel.getByRole("img").locator("polyline").evaluate(el =>
    Array.from((el as SVGPolylineElement).points, point => ({ x: point.x, y: (56 - point.y) / 49 })));
}

async function invalid(field: Locator, text: string)
{
  await field.fill(text);
  await field.press("Enter");
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await field.press("Escape");
}

test("placed AM exposes the modulation envelope and retains arbitrary data per channel", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture } = await placedGenerator(page);
  await button("Modulation").click();
  await expect(select("Modulation type")).toHaveValue("am");
  await expect(select("Modulation type").locator('option[value="pwm"]')).toHaveJSProperty("disabled", true);
  await expect(button("Sum")).toBeDisabled();
  await expect(select("Modulation source")).toHaveValue("internal");
  await expect(select("Modulation waveform")).toHaveValue("sine");
  await invalid(field("Modulation rate"), "0.001 Hz");
  await invalid(field("AM depth"), "121 %");
  await edit("Modulation rate", "250 Hz");
  await edit("AM depth", "60 %");
  await button("Output 1").click();
  await expect.poll(() => wave().modulation).toMatchObject({ kind: "am", rateHz: 250, depthPercent: 60 });
  await expect(panel).toContainText("Preview · 8 ms");
  const envelope = await trace(panel);
  // Compare two positive carrier peaks half a modulation period apart.
  const peak = 0.6 * Math.sin(2 * Math.PI * 250 * 0.00125);
  expect(envelope[160].y / envelope[416].y).toBeCloseTo((1 + peak) / (1 - peak), 2);
  await capture("am");
  await panel.getByRole("checkbox", { name: "Suppress carrier" }).check();
  await expect.poll(() => wave().modulation?.suppressed).toBe(true);
  await expect.poll(async () => (await trace(panel))[416].y).toBeLessThan(0);
  await select("Modulation waveform").selectOption("arbitrary");
  const data = field("Arbitrary samples");
  await data.fill("0 1 -1");
  await expect(button("Apply samples")).toBeDisabled();
  await data.fill("1 0 0 0 -1 0 0 0");
  await button("Apply samples").click();
  await expect.poll(() => wave().samples).toEqual([1, 0, 0, 0, -1, 0, 0, 0]);
  expect(wave(2).samples).not.toEqual(wave().samples);
  expect(wave(2).mode).toBe("continuous");
});

test("internal FM and simulated external PM have separate phases, rates and accepted inputs", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture, channel } = await placedGenerator(page);
  await button("Modulation").click();
  await select("Modulation type").selectOption("fm");
  await invalid(field("Frequency deviation"), "1001 Hz");
  await edit("Frequency deviation", "250 Hz");
  await edit("Modulation rate", "500 Hz");
  await button("Output 1").click();
  await expect(panel).toContainText("Preview · 4 ms");
  // At t = 0.5 ms the integrated sine adds 0.5 radians to half a turn.
  const fm = await trace(panel);
  expect(fm[128].y).toBeCloseTo(-Math.sin(0.5), 2);
  await capture("fm");

  await channel(2);
  await button("Modulation").click();
  await select("Modulation type").selectOption("pm");
  await expect(field("Phase")).toBeDisabled();
  await invalid(field("Phase deviation"), "361");
  await edit("Phase deviation", "45");
  await select("Modulation source").selectOption("external");
  await expect(select("Modulation waveform")).toHaveCount(0);
  await expect(field("Modulation rate")).toHaveCount(0);
  await invalid(field("External rate"), "1000001");
  await edit("External rate", "2000");
  const input = field("External voltages");
  await input.fill("5, 6, -5");
  await expect(button("Apply input")).toBeDisabled();
  expect(wave(2).modulation?.externalVolts).toEqual([-5, 0, 5, 0]);
  await input.fill("5, -5, 0, 5");
  await button("Apply input").click();
  await button("Output 2").click();
  await expect.poll(() => wave(2).modulation).toMatchObject({
    source: "external", kind: "pm", deviationDegrees: 45, externalRateHz: 2000, externalVolts: [5, -5, 0, 5],
  });
  await expect(panel).toContainText("Preview · 4 ms");
  const pm = await trace(panel);
  expect(pm[0].y).toBeCloseTo(Math.SQRT1_2, 3);
  expect(pm[128].y).toBeCloseTo(Math.SQRT1_2, 3);
  expect(pm[256].y).toBeCloseTo(0, 3);
  await capture("pm");
  await channel(1);
  await expect(select("Modulation type")).toHaveValue("fm");
  await expect(field("Frequency deviation")).toHaveValue("250 Hz");
  expect(wave().modulation?.source).toBe("internal");
  expect(await trace(panel)).toEqual(fm);
});

test("only a pulse gets PWM and linked width and duty deviations move the displayed crossings", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture } = await placedGenerator(page);
  await button("Pulse").click();
  await edit("Rise time", "20 us");
  await edit("Fall time", "20 us");
  await button("Modulation").click();
  await expect.poll(() => wave().modulation?.kind).toBe("pwm");
  await expect(select("Modulation type")).toBeDisabled();
  await invalid(field("Width deviation"), "500 us");
  await edit("Width deviation", "100 us");
  await expect(field("Duty deviation")).toHaveValue("10 %");
  await edit("Duty deviation", "15 %");
  await expect(field("Width deviation")).toHaveValue("150 µs");
  await select("Modulation source").selectOption("external");
  await field("External voltages").fill("5 -5");
  await button("Apply input").click();
  await button("Output 1").click();
  await expect(panel).toContainText("Preview · 4 ms");
  const pulses = await trace(panel);
  // Width is measured between the rising and falling 50% crossings.
  const width = (i: number) => (pulses[i + 2].x + pulses[i + 3].x - pulses[i].x - pulses[i + 1].x) / 2 * 10;
  expect(width(0)).toBeCloseTo(650);
  expect(width(4)).toBeCloseTo(350);
  await capture("pwm");
  await button("Sine").click();
  await expect(select("Modulation type")).toHaveValue("am");
  await button("Noise").click();
  await expect(button("Modulation")).toBeDisabled();
  await expect.poll(() => wave().mode).toBe("continuous");
  await button("Arbitrary").click();
  await select("Arbitrary timing").selectOption("sampleRate");
  await expect(button("Modulation")).toBeDisabled();
  await expect(button("Sum")).toBeDisabled();
});

test("ASK applies a checked bitstream and reverses the selected level on negative polarity", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture } = await placedGenerator(page);
  await button("Modulation").click();
  await select("Modulation type").selectOption("ask");
  await invalid(field("Alternate amplitude"), "11 V");
  await edit("Alternate amplitude", "250 mV");
  await select("Modulation source").selectOption("external");
  await expect(field("Key rate")).toHaveCount(0);
  await field("External bits").fill("0".repeat(8193));
  await expect(button("Apply input")).toBeDisabled();
  await field("External bits").fill("0120");
  await expect(button("Apply input")).toBeDisabled();
  await field("External bits").fill("0101");
  await button("Apply input").click();
  await button("Output 1").click();
  await expect.poll(() => wave().modulation?.bits).toEqual([false, true, false, true]);
  await expect(panel).toContainText("Preview · 8 ms");
  const ask = await trace(panel);
  expect(ask[32].y).toBeCloseTo(0.25, 3);
  expect(ask[160].y).toBeCloseTo(1, 3);
  await capture("ask");
  await select("Polarity").selectOption("negative");
  await expect.poll(() => wave().modulation?.inverted).toBe(true);
  await expect(panel).toContainText("Low 1 Vpp · High 250 mVpp");
  await expect.poll(async () => (await trace(panel))[32].y).toBeCloseTo(1, 3);
  expect((await trace(panel))[160].y).toBeCloseTo(0.25, 3);
});

test("FSK and PSK preserve the other output when changing key rate and phase", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture, channel, saved } = await placedGenerator(page);
  await button("Modulation").click();
  await select("Modulation type").selectOption("fsk");
  await invalid(field("Key rate"), "0");
  await edit("Key rate", "500 Hz");
  await edit("Hop frequency", "2 kHz");
  await button("Output 1").click();
  await expect(panel).toContainText("Preview · 4 ms");
  const fsk = await trace(panel);
  // 1 kHz in the first millisecond, 2 kHz in the second.
  expect(fsk[64].y).toBeCloseTo(1, 3);
  expect(fsk[288].y).toBeCloseTo(1, 3);
  expect(fsk[320].y).toBeCloseTo(0, 3);
  await capture("fsk");
  await channel(2);
  await button("Modulation").click();
  await select("Modulation type").selectOption("psk");
  await invalid(field("Alternate phase"), "361");
  await edit("Alternate phase", "90");
  await select("Modulation source").selectOption("external");
  await field("External bits").fill("1 0");
  await button("Apply input").click();
  await button("Output 2").click();
  await expect.poll(() => saved.get("generator")?.settings.channels[1].modulation).toMatchObject({
    kind: "psk", alternateDegrees: 90, source: "external", bits: [true, false],
  });
  await expect(panel).toContainText("Preview · 4 ms");
  const psk = await trace(panel);
  expect(psk[0].y).toBeCloseTo(1, 3);
  expect(psk[256].y).toBeCloseTo(0, 3);
  await capture("psk");
  expect(wave().modulation).toMatchObject({ kind: "fsk", rateHz: 500, hopHz: 2000 });
  for (const n of [1, 2]) { await expect(button("Output " + n)).toHaveAttribute("aria-pressed", "true"); }
  await button("Harmonic").click();
  await expect(button("Modulation")).toBeDisabled();
  await expect.poll(() => wave(2).mode).toBe("continuous");
});

test("Sum adds a second tone at the selected load, shows clipping and clears for unsupported carriers", async ({ page }) =>
{
  const { panel, button, select, field, edit, wave, capture, channel } = await placedGenerator(page);
  await select("Output load").selectOption("finite");
  await button("Output 1").click();
  const original = await trace(panel);
  await button("Sum").click();
  await expect(select("Sum source")).toHaveValue("sine");
  await invalid(field("Sum ratio"), "101 %");
  await edit("Sum frequency", "2 kHz");
  await edit("Sum ratio", "50 %");
  await expect.poll(() => wave().sum).toMatchObject({ enabled: true, source: "sine", ratioPercent: 50, frequencyHz: 2000 });
  await expect(panel).toContainText("Added amplitude · 500 mVpp");
  await expect.poll(async () => (await trace(panel)).length).toBe(1025);
  const summed = await trace(panel);
  // Recover the relative 2 kHz and 1 kHz content from two displayed cycles.
  const spectrum = (bin: number) => summed.slice(0, -1).reduce((sum, p, i) =>
    sum + p.y * Math.sin(2 * Math.PI * i * bin / 1024), 0);
  expect(spectrum(4) / spectrum(2)).toBeCloseTo(0.5, 3);
  await capture("sum");
  await button("Sum").click();
  await expect.poll(async () => trace(panel)).toEqual(original);
  await edit("Amplitude (Vpp)", "10 V");
  await button("Sum").click();
  await expect(panel).toContainText("Clipped");
  await expect(panel).toContainText("-5 V to 5 V");
  await select("Sum source").selectOption("arbitrary");
  await field("Arbitrary samples").fill("1 0 0 0 -1 0 0 0");
  await button("Apply samples").click();
  await expect.poll(() => wave().samples).toEqual([1, 0, 0, 0, -1, 0, 0, 0]);
  await channel(2);
  await expect(button("Sum")).toHaveAttribute("aria-pressed", "false");
  await channel(1);
  await button("Burst").click();
  await expect(button("Sum")).toBeDisabled();
  await expect.poll(() => wave().sum?.enabled).toBe(false);
  await button("Continuous").click();
  await button("Sum").click();
  await button("DC").click();
  await expect(button("Sum")).toBeDisabled();
  await expect.poll(() => wave().sum?.enabled).toBe(false);
  await expect(panel).not.toContainText("Clipped");
});
