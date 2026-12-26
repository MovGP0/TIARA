import { expect, test } from "@playwright/test";
import { readRFTrain } from "../src/instruments/rfTrainList";
import { placed } from "./fixtures/rf";

const train = [
  "SN,OnTime,OffTime,Repeat,DwellTime",
  "1,500 ns,500 ns,2,2 us",
  "2,1 us,2 us,1,3 us",
  "3,2,1,2,6",
].join("\n");

test("placed DSG815 loads, previews and selects a pulse train independently of single timing and the other generator", async ({ page }, info) =>
{
  const { panel, button, select, dial, devices, open } = await placed(page);
  await button("PULSE").click();
  await dial("Width", "25 us");
  await expect(select("Pulse mode")).toHaveValue("single");
  const input = panel.getByLabel("Load train");
  const file = (text: string) => input.setInputFiles({ name: "train.csv", mimeType: "text/csv", buffer: Buffer.from(text) });
  await file("1,2,0");
  await expect(panel.getByRole("alert")).toContainText("positive whole repeat count");
  await expect(select("Pulse mode")).toHaveValue("single");
  await file(train);
  await expect(select("Pulse mode")).toHaveValue("train");
  const rows = panel.getByRole("table", { name: "Pulse train list" });
  await expect(rows).toContainText("500 ns");
  await expect(panel).toContainText("5 pulses · 11 µs per train");
  await expect(panel.getByRole("img", { name: "Pulse train timing" })).toBeVisible();
  for (const name of ["Period", "Width"])
  { await expect(panel.getByRole("textbox", { name, exact: true })).toBeDisabled(); }
  await button("Pulse out").click();
  await button("Modulation").click();
  await button("RF output").click();
  await expect(panel).toContainText("Pulse out high");
  await expect.poll(() => devices.get("1")?.settings.train).toEqual({ enabled: true, rows: readRFTrain(train) });
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("train.png") });
  await file("1,1,2,1,9");
  await expect(panel.getByRole("alert")).toContainText("DwellTime");
  await expect(rows).toContainText("500 ns");
  expect(devices.get("1")?.settings.train).toEqual({ enabled: true, rows: readRFTrain(train) });
  await button("View train").click();
  await expect(rows).toBeHidden();
  await select("Pulse mode").selectOption("single");
  await expect(panel).toContainText("25% duty");
  await expect(panel.getByRole("textbox", { name: "Width", exact: true })).toBeEnabled();
  await select("Pulse mode").selectOption("train");
  await select("Pulse source").selectOption("external");
  await expect(select("Pulse mode")).toBeDisabled();
  await expect(input).toBeDisabled();
  await button("Log data").click();
  await button("Close RF signal generator").click();
  const second = await open(2);
  await second.button("PULSE").click();
  await second.select("Pulse source").selectOption("internal");
  await second.panel.getByLabel("Load train").setInputFiles({ name: "other.csv", mimeType: "text/csv", buffer: Buffer.from("3,4") });
  await expect(second.panel).toContainText("1 pulse · 7 µs per train");
  await expect.poll(() => devices.get("2")?.settings.train).toEqual({ enabled: true, rows: readRFTrain("3,4") });
  expect(devices.get("1")?.settings.train).toEqual({ enabled: true, rows: readRFTrain(train) });
});

test("compact train files page through pulse sets on a narrow panel", async ({ page }) =>
{
  const { panel, button } = await placed(page);
  await button("PULSE").click();
  await page.setViewportSize({ width: 360, height: 640 });
  await panel.getByLabel("Load train").setInputFiles({ name: "short.csv", mimeType: "text/csv",
    buffer: Buffer.from("On,Off\n1,2\n3,4\n5,6\n7,8\n9,10\n11,12") });
  await expect(panel).toContainText("1–5 / 6");
  await button("Next sets").click();
  await expect(panel.getByRole("table")).toContainText("23 µs");
  await expect(button("Next sets")).toBeDisabled();
  await button("Previous sets").click();
  await expect(panel).toContainText("1–5 / 6");
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("train imports check serials, time units, repeats and redundant dwell totals", () =>
{
  expect(readRFTrain('1,"2.01 ms",100.5 us,2,4.22 ms')).toEqual([
    { onSeconds: 0.00201, offSeconds: 100.5e-6, repeat: 2 },
  ]);
  expect(readRFTrain("OnTime;OffTime;Repeat\r\n10 ns;1.2;3\r\n500ns;2 µs;1")).toEqual([
    { onSeconds: 10e-9, offSeconds: 1.2e-6, repeat: 3 },
    { onSeconds: 500e-9, offSeconds: 2e-6, repeat: 1 },
  ]);
  expect(readRFTrain("1 10 ns 1e-3 ms 2")).toEqual([{ onSeconds: 10e-9, offSeconds: 1e-6, repeat: 2 }]);
  for (const row of ["", "on,off", "1", "3,1,1,2", "1,1,1,2,5", "1,1,1,2,4,0", "1,2\n1,2,1",
    "1ms,2V", "1,0", "2ns,1", "1,1,-1", "1,1,1.5", "1,1,4294967296", "5 s,5 s,1000", "2,1,"])
  { expect(() => readRFTrain(row)).toThrow(); }
});
