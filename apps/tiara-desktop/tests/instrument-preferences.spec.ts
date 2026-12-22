import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import type { PreferenceAction, PreferenceRecord } from "../src/instruments/preferenceTypes";

type Action = PreferenceAction<"impedance">;
type Saved = PreferenceRecord<"impedance">;

async function open(page: Page, delayRead = false)
{
  const records = new Map<number, Saved>();
  const calls: Action[] = [];
  let delay = delayRead;
  let release: (() => void) | undefined;
  const defaults = (slot: number): Saved => ({
    version: 1, revision: 0, slot,
    profile: { device: "impedance", settings: { mode: "impedance", frequencyHz: slot * 1000 } },
  });
  await page.exposeFunction("requestSettings", async (action: Action) =>
  {
    calls.push(action);
    if (delay)
    {
      delay = false;
      await new Promise<void>(resolve => { release = resolve; });
    }
    const { slot } = action.key;
    const record = records.get(slot) ?? defaults(slot);
    if (action.type === "read") { return record; }
    if (action.revision !== record.revision) { throw new Error("Settings changed in another window"); }
    const next = { ...record, revision: record.revision + 1,
      profile: action.type === "reset" ? defaults(slot).profile : action.profile };
    records.set(slot, next);
    return next;
  });
  await page.addInitScript(() =>
  {
    const client = window as Window & { requestSettings?: (action: Action) => Promise<Saved> };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: (command: string, args: { action: Action }) =>
      {
        if (command !== "instrument_preferences") { throw new Error(command); }
        return client.requestSettings?.(args.action);
      },
    } });
  });
  await page.goto("/tests/fixtures/instrument-preferences.html");
  const output = page.locator("output");
  const click = (name: string) => page.getByRole("button", { name, exact: true }).click();
  const waiting = () => expect.poll(() => Boolean(release)).toBe(true);
  if (delayRead) { await waiting(); } else { await expect(output).toHaveText("1000 Hz"); }
  return {
    calls, output, click, waiting,
    hold: () => { delay = true; },
    resume: () => { release?.(); release = undefined; },
    conflict: () => records.set(1, { ...defaults(1), revision: 1,
      profile: { device: "impedance", settings: { mode: "resistance" } } }),
  };
}

test("late startup does not replace the controls of another meter", async ({ page }) =>
{
  const meter = await open(page, true);
  await expect(meter.output).toHaveText("Loading");
  await meter.click("Switch slot");
  await expect(meter.output).toHaveText("2000 Hz");
  meter.resume();
  await meter.click("Increase");
  await expect(meter.output).toHaveText("2100 Hz");
  await meter.click("Switch slot");
  await expect(meter.output).toHaveText("1000 Hz");
  await meter.click("Switch slot");
  await expect(meter.output).toHaveText("2100 Hz");
});

test("rapid edits run in order and survive a close during the first write", async ({ page }) =>
{
  const meter = await open(page);
  meter.hold();
  await meter.click("Increase");
  await meter.waiting();
  await meter.click("Increase");
  await meter.click("Increase");
  await meter.click("Toggle meter");
  await meter.click("Toggle meter");
  await expect(meter.output).toHaveText("Loading");
  expect(meter.calls.map(action => action.type)).toEqual(["read", "save"]);
  meter.resume();
  await expect(meter.output).toHaveText("1300 Hz");
  expect(meter.calls.map(action => action.type === "read" ? "read" : action.revision)).toEqual(["read", 0, 1, 2, "read"]);
  await meter.click("Reset");
  await expect(meter.output).toHaveText("1000 Hz");
  await meter.click("Resistance");
  await expect(meter.output).toHaveText("DC");
  await page.reload();
  await expect(meter.output).toHaveText("DC");
});

test("a stale write cancels queued changes until the latest settings are reloaded", async ({ page }) =>
{
  const meter = await open(page);
  meter.conflict();
  meter.hold();
  await meter.click("Increase");
  await meter.waiting();
  await meter.click("Reset");
  meter.resume();
  await expect(page.getByRole("alert")).toContainText("Settings changed");
  await meter.click("Reload");
  await expect(meter.output).toHaveText("DC");
  expect(meter.calls.map(action => action.type)).toEqual(["read", "save", "read"]);
  await meter.click("Increase");
  await expect(meter.output).toHaveText("100 Hz");
});
