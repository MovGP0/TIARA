import { expect, test } from "@playwright/test";
import { readFlatness } from "../src/instruments/rfFlatness";
import { placed } from "./fixtures/rf";

test("RF flatness distinguishes numbered mHz lists, grouped frequency digits and unnumbered Hz pairs", () =>
{
  const rows = [{ frequencyHz: 1.25e6, correctionDb: -3.25 }, { frequencyHz: 1.5e9, correctionDb: 0.5 }];
  for (const list of [
    "SN,Freq,Level\r\n1,1.250 000 00 MHz,−3.25 dB\r\n2,1.5 GHz,+0.5 dB",
    "SN Freq Level\n1 1.250 000 00 MHz -3.25 dB\n2 1.5 GHz +0.5 dB",
    "SN,Freq,Level\n1,1250000000,-3.25\n2,1500000000000,0.5",
    "SN,Frequency (Hz),Correction (dB)\n1,1250000,-3.25\n2,1500000000,0.5",
    "FrequencyHz,CorrectionDb\n1250000,-3.25\n1.5e9,+.5",
    "1250000,-3.25\n1500000000,0.5",
    "1.25MHz -3.25dB\n1500000kHz +0.5dB",
  ]) { expect(readFlatness(list)).toEqual(rows); }

  for (const list of [
    "", "SN,Freq,Level", "1 MHz,0 dBm", "1 MHz,+3 dB,4", "1 MHz,NaN", "1 MHz,1e500",
    "2,1 MHz,1", "SN,Freq,Level\n1 MHz,0", "1,1 MHz,0\n3,2 MHz,1", "1 MHz,0\n1e6,2",
    "1 MHz,0\n900 kHz,0", "8 kHz,0", "1.51 GHz,0", "10 kHz,131", "1,9000,1",
  ]) { expect(() => readFlatness(list)).toThrow(); }
});

test("placed RF units change the nominal readout while preserving the original 50 Ω level", async ({ page }) =>
{
  const { panel, devices, select, dial, button } = await placed(page);
  const unit = select("Level unit");
  const nominal = panel.locator(".vi-screen b").first();
  const level = () => devices.get("1")?.settings.levelDbm;
  await button("RF output").click();
  for (const [value, text] of [
    ["dbmv", "36.9897 dBmV"], ["dbuv", "96.9897 dBµV"], ["volts", "0.070710678 V"],
    ["watts", "0.0001 W"], ["dbm", "-10 dBm"],
  ])
  {
    await unit.selectOption(value);
    await expect(nominal).toContainText(text + " · 70.7107 mV RMS");
    await expect.poll(() => devices.get("1")?.settings.level?.unit).toBe(value);
    expect(level()).toBe(-10);
    expect(devices.get("1")?.enabled).toBe(true);
  }

  await unit.selectOption("watts");
  await dial("Level (W)", "0");
  await expect(panel.getByRole("alert")).toBeVisible();
  expect(level()).toBe(-10);
  await dial("Level (W)", "1 mW");
  await expect.poll(level).toBeCloseTo(0, 10);
  await unit.selectOption("volts");
  await dial("Level (V)", "100 mV");
  await expect.poll(level).toBeCloseTo(10 * Math.log10(0.1 ** 2 / 50 * 1000), 10);
  for (const [value, name, reference] of [["dbmv", "dBmV", 1e-3], ["dbuv", "dBµV", 1e-6]] as const)
  {
    await unit.selectOption(value);
    await dial("Level (" + name + ")", "30");
    const rms = reference * 10 ** (30 / 20);
    await expect.poll(level).toBeCloseTo(10 * Math.log10(rms ** 2 / 50 * 1000), 10);
  }
});

test("placed DSG815 inspects flatness before applying it and keeps the previous list on errors", async ({ page }, info) =>
{
  const { panel, devices, select, button, saved } = await placed(page);
  const state = () => devices.get("1")?.settings.level;
  const file = (text: string) => panel.getByLabel("Load flatness").setInputFiles({
    name: "flatness.csv", mimeType: "text/csv", buffer: Buffer.from(text),
  });
  const enable = button("Flatness");
  const list = panel.getByRole("table", { name: "Flatness list" });
  await expect(enable).toBeDisabled();
  await select("Level unit").selectOption("watts");
  await file("SN,Freq,Level\n1,500 kHz,+5 dB\n2,1.5 MHz,+15 dB");
  await expect(list).toContainText("500 kHz");
  await expect(list).toContainText("+15 dB");
  await expect(enable).toHaveAttribute("aria-pressed", "false");
  await button("RF output").click();
  await enable.click();
  const settings = { unit: "watts", enabled: true, rows: [
    { frequencyHz: 500000, correctionDb: 5 }, { frequencyHz: 1500000, correctionDb: 15 },
  ] };
  await expect.poll(state).toEqual(settings);
  await expect.poll(() => saved.get("rf")?.settings.level).toEqual(settings);
  await expect(panel).toContainText("0.0001 W · 70.7107 mV RMS");
  await expect(panel).toContainText("UF on");
  await panel.screenshot({ path: info.outputPath("flatness.png") });
  await file("1 MHz,3\n1 MHz,4");
  await expect(panel.getByRole("alert")).toContainText("higher frequency");
  await expect(list).toContainText("+15 dB");
  expect(state()).toEqual(settings);
  expect(devices.get("1")?.settings.levelDbm).toBe(-10);
  await file("10000,1\n20000,2\n30000,3\n40000,4\n50000,5\n60000,6\n70000,-7");
  await expect(enable).toHaveAttribute("aria-pressed", "false");
  await button("Next points").click();
  await expect(list).toContainText("-7 dB");
  await button("Previous points").click();
  await expect(list).toContainText("10 kHz");
  await enable.click();
  await button("Clear list").click();
  await expect.poll(state).toEqual({ unit: "watts", enabled: false, rows: [] });
  await expect(enable).toBeDisabled();
  await expect(list).toHaveCount(0);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
