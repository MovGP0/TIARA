import { test, expect, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Report } from "../src/proteus/Proteus";

async function start(page: Page, missing = false)
{
  const report: Report = {
    session: "p1", name: "Divider.pdsprj", sheet: "CCT000", version: 814, issues: [], nets: ["", "", "GND"],
    devices: [
      { reference: "BAT1", device: "BATTERY", value: "9V", model: "VS", issue: null,
        pins: [{ name: "-", number: "2", net: 2 }, { name: "+", number: "1", net: 0 }] },
      { reference: "R1", device: "RES", value: "1k", model: "R", issue: null,
        pins: [{ name: "1", number: "1", net: 0 }, { name: "2", number: "2", net: 1 }] },
      { reference: "R2", device: missing ? "CUSTOM" : "RES", value: "2k", model: missing ? null : "R",
        issue: missing ? "No verified native model" : null, pins: [{ name: "1", number: "1", net: 1 }, { name: "2", number: "2", net: 2 }] },
      { reference: "GND", device: "$TERGROUND", value: "", model: "GND", issue: null,
        pins: [{ name: "port", number: "", net: 2 }] },
    ],
  };
  await mockTauri(page, ({ report, snapshot, analysis }) =>
  {
    const calls: unknown[] = [];
    let conversions = 0;
    Object.assign(window, { isTauri: true, proteusCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "snapshot") { return snapshot; }
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status") { return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command.endsWith("_proteus")) { calls.push({ command, args }); }
        if (command === "open_proteus") { return report; }
        if (command === "convert_proteus")
        {
          if (++conversions === 1) { throw new Error("Missing VS symbol"); }
          return { ...snapshot, name: "Noname2.tsc", documentId: "2" };
        }
        return null;
      },
    } });
  }, { report, snapshot: { ...emptySnapshot, interactiveOwner: "active", name: "Working.tsm", modified: true }, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="draft-import-proteus"]').click();
  return page.getByRole("dialog", { name: "Import Proteus project" });
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { proteusCalls: unknown[] }).proteusCalls);
}


test("trace distinct unnamed nets and keep unresolved devices out of TSC", async ({ page }) =>
{
  const dialog = await start(page, true);
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
  await dialog.getByLabel("Unresolved (1)").check();
  await expect(dialog.getByText("No verified native model")).toBeVisible();
  await expect(dialog.getByRole("row")).toHaveCount(2);
  await dialog.getByRole("button", { name: "#2 · Unnamed" }).click();
  await expect(dialog.getByRole("row")).toHaveCount(3);
  await expect(dialog.getByText("BAT1")).toHaveCount(0);
  await dialog.getByLabel("Trace net").selectOption("0");
  await expect(dialog.getByText("BAT1")).toBeVisible();
  await expect(dialog.getByText("R2")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect.poll(() => calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    { command: "close_proteus", args: { session: "p1" } },
  ]);
});

test("convert only the inspected session and preserve review after missing symbol errors", async ({ page }) =>
{
  const dialog = await start(page);
  await dialog.getByRole("searchbox").fill("BAT1");
  await dialog.getByRole("searchbox").press("Enter");
  await expect(dialog.getByText("- (2)")).toBeVisible();
  const open = dialog.getByRole("button", { name: "Open as TSC" });
  await open.click();
  await expect(dialog.getByRole("alert")).toContainText("Missing VS symbol");
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    ...Array(2).fill({ command: "convert_proteus", args: { session: "p1" } }),
  ]);
});
