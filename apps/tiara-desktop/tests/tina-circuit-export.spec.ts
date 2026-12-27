import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

for (const format of ["tsm", "tsc"] as const)
{
  test(`confirm a new TINA circuit export without saving over the ${format} document`, async ({ page }) =>
  {
    await mockTauri(page, ({ empty, analysis, format }) =>
    {
      const current = { ...empty, name: "Original." + format, format, modified: true, parts: [
        { id: 1, kind: "R", label: "R1", value: "1k", at: { x: 14, y: 12 }, rotation: "None", mirrored: false, hidden: false,
          locked: false, pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
      ] };
      const requests: unknown[] = [];
      Object.assign(window, { isTauri: true, circuitExports: requests, __TAURI_INTERNALS__: {
        invoke: async (command: string, args: Record<string, unknown> = {}) =>
        {
          if (command === "analysis_status") { return analysis; }
          if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
          if (command === "symbol_libraries") { return []; }
          if (command === "save_document" || command === "edit") { requests.push(command); }
          if (command === "export_tina_circuit")
          {
            requests.push(args);
            if (requests.length === 1) { return null; }
            if (requests.length === 2) { throw new Error("Export would join two nets."); }
            return "D:/Circuits/Copy.tsc";
          }
          return structuredClone(current);
        },
      } });
    }, { empty: emptySnapshot, analysis: emptyAnalysis, format });
    await page.goto("/");
    const dialog = page.getByRole("dialog", { name: "Export TINA circuit" });
    async function open()
    {
      await page.getByRole("menuitem", { name: "File", exact: true }).click();
      await page.getByRole("menuitem", { name: "Export TINA circuit…", exact: true }).click();
      await expect(dialog.getByText(/original circuit stays unchanged/)).toBeVisible();
      await expect(dialog.getByText(/electrical connections would change/)).toBeVisible();
    }
    await open();
    if (format === "tsm")
    {
      await expect(dialog.getByText(/virtual labels as wires and may reroute wire endpoints/)).toBeVisible();
      await expect(dialog).toContainText("Pin spans can change");
      await expect(dialog).toContainText("omits generated ground labels");
      await expect(dialog).toContainText("TIARA refuses unsupported components");
      if (process.env.TIARA_TEXT_SCREENSHOTS)
      {
        await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/tina-circuit-export.png" });
      }
    }
    await dialog.getByRole("button", { name: "Cancel" }).click();
    expect(await page.evaluate(() => Reflect.get(window, "circuitExports"))).toEqual([]);

    const confirm = dialog.getByRole("button", { name: "OK" });
    await open();
    await confirm.click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText(/Exported TINA circuit to/)).toHaveCount(0);
    await open();
    await confirm.click();
    await expect(dialog.getByRole("alert")).toContainText("Export would join two nets.");
    await confirm.click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText("Exported TINA circuit to D:/Circuits/Copy.tsc")).toBeVisible();
    await expect(page.getByRole("tab", { name: /Original/ })).toBeVisible();
    expect(await page.evaluate(() => Reflect.get(window, "circuitExports"))).toEqual([{}, {}, {}]);
  });
}
