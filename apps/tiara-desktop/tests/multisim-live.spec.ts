import { test, expect, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Report } from "../src/multisim-live/MultisimLive";

async function start(page: Page, cancel = false)
{
  const report: Report = {
    session: "session-1", name: "Divider.msjs", nets: ["out", "out", ""], connectors: [["g", "ground"]],
    components: [
      { guid: "a", reference: "R1", kind: "Resistor", symbol: "S1", parameters: { R: "123k" },
        pins: [{ name: "p", number: "4", net: null }, { name: "n", number: "5", net: 0 }] },
      { guid: "b", reference: "C1", kind: "Capacitor", symbol: "S2", parameters: { C: "1u" },
        pins: [{ name: "A", number: "7", net: 0 }, { name: "B", number: "6", net: 1 }] },
    ],
  };
  await mockTauri(page, ({ report, snapshot, analysis, cancel }) =>
  {
    const calls: unknown[] = [];
    let saveCount = 0;
    Object.assign(window, { isTauri: true, msjsCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "snapshot") { return snapshot; }
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_msjs") { calls.push(command); return cancel ? null : report; }
        if (command === "save_msjs_copy")
        {
          calls.push(args);
          saveCount++;
          if (saveCount === 1) { throw new Error("Repeated reference R2"); }
          return saveCount === 2 ? null : "New.msjs";
        }
        if (command === "close_msjs" || command === "edit" || command === "open_document") { calls.push({ command, args }); }
        return null;
      },
    } });
  }, { report, snapshot: { ...emptySnapshot, name: "Working.tsm", modified: true }, analysis: emptyAnalysis, cancel });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="draft-inspect-msjs"]').click();
  return page.getByRole("dialog", { name: "Multisim Live" });
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { msjsCalls: unknown[] }).msjsCalls);
}

test("trace by source net order and active symbol pin, including a duplicate net name", async ({ page }) =>
{
  const dialog = await start(page);
  await expect(dialog.getByText("123k")).toBeVisible();
  await dialog.locator("summary").click();
  await expect(dialog.getByText("ground · g")).toBeVisible();
  await expect(dialog.getByRole("row", { name: "p 4 Unconnected" })).toBeVisible();
  await dialog.getByRole("row", { name: "n 5 #1 · out" }).getByRole("button").click();
  await dialog.getByRole("button", { name: "C1 · A" }).click();
  await expect(dialog.getByText("1u")).toBeVisible();
  await dialog.getByRole("combobox").selectOption("1");
  await expect(dialog.getByRole("button", { name: "C1 · B" })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "R1 · n" })).toHaveCount(0);
  await dialog.getByRole("combobox").selectOption("2");
  await expect(dialog.getByText("No component terminals")).toBeVisible();
  await dialog.getByRole("searchbox").fill("Resistor");
  await dialog.getByRole("searchbox").press("Enter");
  await expect(dialog.getByLabel("Reference", { exact: true })).toHaveValue("R1");
  expect(await calls(page)).toEqual(["open_msjs"]);
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("searchbox")).toHaveValue("");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect.poll(() => calls(page)).toEqual(["open_msjs", { command: "close_msjs", args: { session: "session-1" } }]);
});

test("cancel the picker without replacing the open circuit", async ({ page }) =>
{
  const dialog = await start(page, true);
  await expect.poll(() => calls(page)).toEqual(["open_msjs"]);
  await expect(dialog).toHaveCount(0);
});

test("keep edits after an error and a cancelled save, then save only GUID edits", async ({ page }) =>
{
  const dialog = await start(page);
  const input = dialog.getByLabel("Reference", { exact: true });
  const save = dialog.getByRole("button", { name: "Save a copy…" });
  await input.fill("R2");
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText("Repeated reference R2");
  await input.fill("R3");
  await save.click();
  await expect(input).toHaveValue("R3");
  await expect(dialog.getByRole("status")).toContainText("Edited references");
  await save.click();
  await expect(dialog.getByRole("status")).toHaveText("Saved New.msjs");
  expect((await calls(page)).at(-1)).toEqual({ session: "session-1", edits: [["a", "R3"]] });
  await dialog.getByRole("button", { name: "Reset references" }).click();
  await expect(input).toHaveValue("R1");
});
