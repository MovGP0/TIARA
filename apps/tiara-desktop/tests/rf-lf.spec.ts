import { expect, test } from "@playwright/test";
import { Recording } from "../src/instruments/recording";
import { placed } from "./fixtures/rf";

test("RF and LF outputs use separate placed terminal pairs and settings", async ({ page }, info) =>
{
  const { button, calls, devices, open, panel, dial, saved } = await placed(page, undefined, [true, true, true, true]);
  expect(calls.find(c => c.type === "addRf")).toMatchObject({
    channels: [{ number: 1 }, { number: 2 }],
  });
  await button("LF output").click();
  await expect(button("LF output")).toHaveAttribute("aria-pressed", "true");
  await expect(button("RF output")).toHaveAttribute("aria-pressed", "false");
  await dial("LF frequency", "0");
  await dial("LF DC", "-2");
  await expect.poll(() => devices.get("1")?.settings.lf?.volts).toBe(-2);
  await dial("LF DC", "1.5");
  await expect.poll(() => devices.get("1")?.settings.lf?.volts).toBe(1.5);
  await dial("LF frequency", "10000");
  await expect(panel.getByRole("textbox", { name: "LF peak" })).toBeVisible();
  await button("LF square").click();
  await expect(button("LF square")).toHaveAttribute("aria-pressed", "true");
  await button("RF output").click();
  await expect(button("RF output")).toHaveAttribute("aria-pressed", "true");
  await expect(button("LF output")).toHaveAttribute("aria-pressed", "true");
  expect(devices.get("1")?.settings.lf).toEqual({ frequencyHz: 10000, waveform: "square", volts: 1.5 });
  await expect.poll(() => saved.get("rf")?.settings.lf?.waveform).toBe("square");
  const record = new Recording();
  const source = devices.get("1")!;
  record.append({ state: "live", frames: [], measurements: [], ended: false,
    device: { instance: "1", channels: [], rf: { ...source, levelDbm: -5 } } });
  expect(record.csv()).toContain(",1,-5,set_dBm");
  expect(record.csv()).toContain(",2,1.5,set_Vpk");
  record.clear();
  record.append({ state: "live", frames: [], measurements: [], ended: false,
    device: { instance: "1", channels: [], rf: { ...source, enabled: false,
      settings: { ...source.settings, lf: { frequencyHz: 0, volts: -2, waveform: "sine" } } } } });
  expect(record.csv()).toContain(",2,-2,set_V\n");
  expect(record.csv()).not.toContain("set_dBm");
  await panel.getByRole("region", { name: "Low frequency output" }).scrollIntoViewIfNeeded();
  await panel.screenshot({ path: info.outputPath("lf.png") });
  await button("Reset").click();
  await expect(button("LF output")).toHaveAttribute("aria-pressed", "false");
  await expect(button("RF output")).toHaveAttribute("aria-pressed", "false");
  await button("Close RF signal generator").click();
  const other = await open(2);
  await expect(other.button("LF output")).toBeDisabled();
  await expect(other.button("RF output")).toBeEnabled();
});
