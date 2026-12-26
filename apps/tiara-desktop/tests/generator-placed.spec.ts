import { expect, test, type Page } from "@playwright/test";
import { placedGenerator } from "./fixtures/generator";

async function delayEntry(page: Page)
{
  // Hold the acknowledgement until the test releases it, independently of browser speed.
  let release!: () => void;
  const pending = new Promise<void>(resolve => { release = resolve; });
  let waiting = false;
  await page.exposeFunction("waitForEntry", () => { waiting = true; return pending; });
  await page.evaluate(() =>
  {
    type Request = { type: string; control?: unknown };
    const port = window as unknown as { instrument: (request: Request) => Promise<unknown>; waitForEntry: () => Promise<void> };
    const send = port.instrument;
    port.instrument = async request =>
    {
      const response = await send(request);
      if (request.type === "generator" && typeof request.control === "object" && request.control && "entry" in request.control)
      { await port.waitForEntry(); }
      return response;
    };
  });
  return { release, waiting: () => waiting };
}

test("a second level entry can restore the displayed dBm while RMS acknowledgement is pending", async ({ page }) =>
{
  const { field, select, edit, wave, channel, calls } = await placedGenerator(page);
  await select("Output load").selectOption("finite");
  await edit("Amplitude (Vpp)", "2 V");
  await expect(field("Level (dBm)")).toHaveValue("10 dBm");
  const { release, waiting } = await delayEntry(page);
  await edit("RMS voltage", "500 mV");
  await expect.poll(() => wave().amplitudeVpp).toBeCloseTo(Math.SQRT2, 10);
  await expect.poll(waiting).toBe(true);
  // Re-entering a rounded readout on the idle channel must preserve precision.
  await channel(2);
  await edit("RMS voltage", await field("RMS voltage").inputValue());
  await channel(1);
  // This is the old display, but the queued RMS command changes it.
  await expect(field("Level (dBm)")).toHaveValue("10 dBm");
  await edit("Level (dBm)", "10 dBm");
  release();
  await expect.poll(() => wave().amplitudeVpp).toBeCloseTo(2, 10);
  await expect(field("Amplitude (Vpp)")).toHaveValue("2 V");
  expect(wave(2).amplitudeVpp).toBe(1);
  const channels = calls.flatMap(c => c.type === "generator" && typeof c.control === "object" && "entry" in c.control ? [c.control.entry.channel] : []);
  expect(channels).toEqual([1, 1]);
});

test("a shape click committing a linked edit on blur preserves the delayed result and the selected output", async ({ page }) =>
{
  const { field, button, channel, wave, saved } = await placedGenerator(page);
  const { release, waiting } = await delayEntry(page);
  await field("High level").fill("1.5 V");
  await button("Pulse").click();
  await expect.poll(waiting).toBe(true);
  await channel(2);
  release();
  await expect.poll(() => wave()).toMatchObject({ shape: "pulse", amplitudeVpp: 2, offsetVolts: 0.5 });
  await expect.poll(() => saved.get("generator")?.settings.channels[0]).toMatchObject({
    shape: "pulse", amplitudeVpp: 2, offsetVolts: 0.5,
  });
  expect(wave(2)).toMatchObject({ shape: "sine", amplitudeVpp: 1, offsetVolts: 0 });
  await expect(field("High level")).toHaveValue("500 mV");
  await channel(1);
  await expect(field("High level")).toHaveValue("1.5 V");
  await expect(field("Pulse width")).toHaveValue("500 µs");
});

test("placed pulse width and duty follow the two 50% crossings of an asymmetric preview", async ({ page }) =>
{
  const { panel, button, field, edit, wave, calls, capture, channel } = await placedGenerator(page);
  expect(calls.find(c => c.type === "addGenerator")?.channels).toEqual([1, 2].map(number => ({
    number, port: { type: "voltage", leads: ["+", "-"].map(sign =>
      ({ type: "pin", value: { part: 1, name: "CH" + number + sign } })) },
  })));
  await button("Pulse").click();
  await button("Output 1").click();
  await edit("Duty", "40 %");
  await expect(field("Pulse width")).toHaveValue("400 µs");
  await edit("Pulse width", "250 us");
  await expect(field("Duty")).toHaveValue("25 %");
  await edit("Rise time", "50 us");
  await edit("Fall time", "100 us");
  await expect.poll(() => wave()).toMatchObject({ dutyPercent: 25, riseSeconds: 50e-6, fallSeconds: 100e-6 });
  const path = panel.getByRole("img", { name: "CH1 waveform preview" }).locator("polyline");
  await expect(path).toHaveAttribute("points", /^0\.00,105\.00 12\.50,7\.00 43\.75,7\.00 68\.75,105\.00 /);
  // One period occupies 200 SVG units. Check both measured edge spans
  // and the separation between their midpoints on this nonuniform trace.
  const positions = await path.evaluate(el => Array.from((el as SVGPolylineElement).points, p => p.x));
  const scale = 1000 / 200;
  expect((positions[1] - positions[0]) * scale * 0.8).toBeCloseTo(50);
  expect((positions[3] - positions[2]) * scale * 0.8).toBeCloseTo(100);
  expect((positions[2] + positions[3] - positions[0] - positions[1]) / 2 * scale).toBeCloseTo(250);
  await capture("pulse-edges");

  for (const [label, invalid] of [["Rise time", "9 ns"], ["Fall time", "157 us"], ["Pulse width", "15 ns"], ["Pulse width", "999.98 us"]])
  {
    await edit(label, invalid);
    await expect(field(label)).toHaveAttribute("aria-invalid", "true");
    await expect(panel.getByRole("alert")).toBeVisible();
    await field(label).press("Escape");
  }
  expect(wave()).toMatchObject({ dutyPercent: 25, riseSeconds: 50e-6, fallSeconds: 100e-6 });
  await edit("Pulse width", "100 us");
  await expect(field("Fall time")).toHaveValue("62.5 µs");
  await expect(field("Rise time")).toHaveValue("50 µs");
  await edit("Duty", "5 %");
  await expect(field("Pulse width")).toHaveValue("50 µs");
  await expect(field("Rise time")).toHaveValue("31.25 µs");
  await expect(field("Fall time")).toHaveValue("31.25 µs");
  await edit("Frequency", "2 kHz");
  await expect(field("Pulse width")).toHaveValue("25 µs");
  await expect(field("Rise time")).toHaveValue("15.625 µs");
  await expect(field("Fall time")).toHaveValue("15.625 µs");
  await expect.poll(() => wave()).toMatchObject({ frequencyHz: 2000, dutyPercent: 5, riseSeconds: 15.625e-6, fallSeconds: 15.625e-6 });
  await channel(2);
  expect(wave(2)).toMatchObject({ shape: "sine", dutyPercent: 50, riseSeconds: 1e-8, fallSeconds: 1e-8 });
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "false");
});

test("period and voltage entries update only the selected channel and round-trip sine and square at 50 Ω", async ({ page }) =>
{
  const { panel, button, field, select, edit, wave, calls, channel, saved, capture } = await placedGenerator(page);
  await edit("Period", "500 us");
  await expect(field("Frequency")).toHaveValue("2 kHz");
  await edit("Frequency", "4 kHz");
  await expect(field("Period")).toHaveValue("250 µs");
  await edit("High level", "1.5 V");
  await expect(field("Amplitude (Vpp)")).toHaveValue("2 V");
  await expect(field("Offset")).toHaveValue("500 mV");
  await edit("Low level", "2 V");
  await expect(panel.getByRole("alert")).toContainText("High level");
  await expect(field("Low level")).toHaveValue("-500 mV");
  expect(wave()).toMatchObject({ amplitudeVpp: 2, offsetVolts: 0.5 });
  await edit("Low level", "-1.5 V");
  await expect(panel.getByRole("alert")).toHaveCount(0);
  await expect(field("Amplitude (Vpp)")).toHaveValue("3 V");
  await expect(field("Offset")).toHaveValue("0 V");
  await expect(field("Level (dBm)")).toBeDisabled();
  await select("Output load").selectOption("finite");
  await edit("Amplitude (Vpp)", "2 V");
  await expect(field("Level (dBm)")).toHaveValue("10 dBm");
  await expect(field("RMS voltage")).toHaveValue(/^707\.10678.* mV$/);
  await edit("RMS voltage", "500 mV");
  await expect.poll(() => wave().amplitudeVpp).toBeCloseTo(Math.SQRT2, 10);
  await edit("Level (dBm)", "10 dBm");
  await expect(field("Amplitude (Vpp)")).toHaveValue("2 V");
  await button("Output 1").click();
  await capture("linked-levels");
  await channel(2);
  await expect(field("Level (dBm)")).toBeDisabled();
  await button("Square").click();
  await select("Output load").selectOption("finite");
  await expect(field("RMS voltage")).toHaveValue("500 mV");
  const squareDbm = 10 * Math.log10(0.5 ** 2 / 50 * 1000);
  await expect(field("Level (dBm)")).toHaveValue(/^6\.9897.* dBm$/);
  await edit("RMS voltage", "1 V");
  await expect(field("Amplitude (Vpp)")).toHaveValue("2 V");
  await edit("Level (dBm)", String(squareDbm));
  await expect(field("Amplitude (Vpp)")).toHaveValue("1 V");
  await expect.poll(() => saved.get("generator")?.settings.channels[1].amplitudeVpp).toBeCloseTo(1, 10);
  await edit("Load", "100 Ω");
  await expect(field("Level (dBm)")).toHaveValue(/^3\.9794.* dBm$/);
  await select("Output load").selectOption("high");
  await expect(field("Level (dBm)")).toBeDisabled();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  expect(wave()).toMatchObject({ shape: "sine", frequencyHz: 4000, loadOhms: 50 });
  expect(wave().amplitudeVpp).toBeCloseTo(2, 10);
  const entries = calls.flatMap(c => c.type === "generator" && typeof c.control === "object" && "entry" in c.control ? [c.control.entry] : []);
  expect(entries.map(e => [e.channel, Object.keys(e.value)[0]])).toEqual([
    [1, "periodSeconds"], [1, "highVolts"], [1, "lowVolts"], [1, "lowVolts"],
    [1, "rmsVolts"], [1, "dbm"], [2, "rmsVolts"], [2, "dbm"],
  ]);
});

test("arbitrary point timing preserves order, repeat duration, exclusive controls and edit depth", async ({ page }) =>
{
  const { panel, button, field, edit, select, wave, capture } = await placedGenerator(page);
  await button("Arbitrary").click();
  const mode = select("Arbitrary timing");
  const samples = field("Arbitrary samples");
  const apply = button("Apply samples");
  await expect(mode).toHaveValue("frequency");
  await expect(field("Sample rate")).toBeDisabled();
  await samples.fill("0 ".repeat(8193));
  await expect(apply).toBeDisabled();
  await samples.fill("0 ".repeat(8192));
  await apply.click();
  await expect.poll(() => wave().samples.length).toBe(8192);
  const rows = [0, 1, -0.5, 0.5, -1, 0, 0.25, -0.25];
  await samples.fill(rows.join(", "));
  await apply.click();
  await expect.poll(() => wave().samples).toEqual(rows);
  await mode.selectOption("sampleRate");
  await expect(field("Frequency")).toBeDisabled();
  await expect(field("Period")).toBeDisabled();
  await expect(button("Sweep")).toBeDisabled();
  await expect(button("Burst")).toBeDisabled();
  for (const invalid of ["0", "61 MSa/s"])
  {
    await edit("Sample rate", invalid);
    await expect(field("Sample rate")).toHaveAttribute("aria-invalid", "true");
  }
  await edit("Sample rate", "32 kSa/s");
  await expect.poll(() => wave().sampleRateHz).toBe(32000);
  await expect(panel).toContainText("Preview · 500 µs");
  await expect(field("Frequency")).toHaveValue("4 kHz");
  await expect(field("Period")).toHaveValue("250 µs");
  const points = await panel.getByRole("img").locator("polyline").evaluate(el =>
    Array.from((el as SVGPolylineElement).points, p => [p.x, p.y]));
  for (const [i, value] of [...rows, ...rows].entries())
  {
    expect(points[2 * i]).toEqual([25 * i, 56 - 49 * value]);
    expect(points[2 * i + 1]).toEqual([25 * (i + 1), 56 - 49 * value]);
  }
  await button("Output 1").click();
  await capture("point-clock");
  await samples.fill("0 ".repeat(16385));
  await expect(apply).toBeDisabled();
  await samples.fill("0 ".repeat(16384));
  await apply.click();
  await expect.poll(() => wave().samples.length).toBe(16384);
  await expect(mode.locator('option[value="frequency"]')).toHaveJSProperty("disabled", true);
  await button("Sine").click();
  await expect(field("Frequency")).toBeEnabled();
  await expect(field("Frequency")).toHaveValue("1 kHz");
  await button("Arbitrary").click();
  await expect(mode).toHaveValue("sampleRate");
  await expect(field("Sample rate")).toHaveValue("32 kSa/s");
  await expect(panel).toContainText("16384 points");
  await expect(panel).toContainText("512 ms per cycle");
  await samples.fill(rows.join(" "));
  await apply.click();
  await expect.poll(() => wave().samples).toEqual(rows);
  await mode.selectOption("frequency");
  await expect(field("Frequency")).toBeEnabled();
  await expect(field("Sample rate")).toBeDisabled();
  await expect.poll(() => wave().sampleRateHz).toBeNull();
  expect(wave(2)).toMatchObject({ shape: "sine", sampleRateHz: null });
});

test("noise seeds replay per channel and reject invalid integers without altering the preview", async ({ page }) =>
{
  const { panel, button, field, edit, channel, wave, capture } = await placedGenerator(page);
  const path = panel.getByRole("img").locator("polyline");
  await button("Noise").click();
  await expect(button("Sweep")).toBeDisabled();
  await expect(button("Burst")).toBeDisabled();
  await edit("Noise seed", "42");
  await expect.poll(() => wave().noiseSeed).toBe(42);
  await expect(panel).toContainText("Preview · 5.12 µs");
  await button("Output 1").click();
  await capture("noise");
  const first = await path.getAttribute("points");
  for (const invalid of ["1.5", "-1", "4294967296"])
  {
    await edit("Noise seed", invalid);
    await expect(field("Noise seed")).toHaveAttribute("aria-invalid", "true");
    await field("Noise seed").press("Escape");
  }
  expect(wave().noiseSeed).toBe(42);
  await channel(2);
  await button("Noise").click();
  await edit("Noise seed", "43");
  await expect.poll(() => wave(2).noiseSeed).toBe(43);
  await expect(path).not.toHaveAttribute("points", first!);
  await edit("Noise seed", "42");
  await expect(path).toHaveAttribute("points", first!);
  await edit("Noise seed", "0");
  await expect.poll(() => wave(2).noiseSeed).toBe(0);
  await channel(1);
  await expect(path).toHaveAttribute("points", first!);
  await expect(field("Noise seed")).toHaveValue("42");
});

test("harmonic selection controls orders 2 through 8 and rejected frequency changes leave both outputs intact", async ({ page }) =>
{
  const { panel, button, field, select, edit, channel, wave, capture } = await placedGenerator(page);
  await button("Output 1").click();
  await channel(2);
  await button("Harmonic").click();
  await button("Output 2").click();
  const menu = select("Harmonic selection");
  const order = (n: number) => panel.getByRole("checkbox", { name: "H" + n + " enabled" });
  await expect(panel.getByRole("checkbox", { name: /^H\d enabled$/ })).toHaveCount(7);
  for (const mask of ["even", "odd", "all"])
  {
    await menu.selectOption(mask);
    await expect(order(2)).toBeDisabled();
    for (let n = 2; n <= 8; n++)
    {
      const active = mask === "all" || n % 2 === (mask === "even" ? 0 : 1);
      await expect(order(n)).toBeChecked({ checked: active });
      await expect(field("H" + n + " phase")).toBeEnabled({ enabled: active });
    }
  }
  await menu.selectOption("custom");
  await order(2).check();
  await order(3).check();
  await edit("H2 amplitude", "400 mV");
  await edit("H3 phase", "90");
  await expect.poll(() => wave(2).harmonics?.orders.slice(0, 2)).toEqual([
    { enabled: true, amplitudeVpp: 0.4, phaseDegrees: 0 },
    { enabled: true, amplitudeVpp: 0.1, phaseDegrees: 90 },
  ]);
  await capture("harmonics");
  await edit("H3 phase", "361");
  await expect(field("H3 phase")).toHaveAttribute("aria-invalid", "true");
  await field("H3 phase").press("Escape");
  await edit("Frequency", "5 MHz");
  await expect.poll(() => wave(2).frequencyHz).toBe(5e6);
  await menu.selectOption("all");
  await expect(panel.getByRole("alert")).toContainText("25 MHz");
  await expect(menu).toHaveValue("custom");
  expect(wave(2).harmonics?.selection).toBe("custom");
  expect(wave()).toMatchObject({ shape: "sine", frequencyHz: 1000 });
  for (const n of [1, 2]) { await expect(button("Output " + n)).toHaveAttribute("aria-pressed", "true"); }
  await edit("Frequency", "1 MHz");
  await expect(panel.getByRole("alert")).toHaveCount(0);
  await page.setViewportSize({ width: 360, height: 720 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
