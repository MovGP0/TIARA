import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import type { PartSymbol } from "../src/types";

const symbol: PartSymbol = JSON.parse(readFileSync(new URL("./fixtures/native-symbol.json", import.meta.url), "utf8"));

for (const installed of [false, true])
{
  test(`native Sources place both editable generators ${installed ? "with registry identities" : "offline"}`, async ({ page }) =>
  {
    await mockTauri(page, ({ empty, installed, symbol }) =>
    {
      const state = { ...empty, format: "tsc", access: "edit" };
      const placements: string[] = [];
      const entries = ["voltage", "current"].map((source) => ({
        id: "id_component_" + source + "_generator", key: "fixture-" + source, name: source + " generator",
        nativeKind: source === "voltage" ? "VG" : "IG", kind: null, category: null,
      }));
      Object.assign(window, { isTauri: true, placements,
        __TAURI_INTERNALS__: { invoke: async (command: string, args: { id?: string; edit?: { type: string; kind: string } } = {}) =>
        {
          if (command === "library_snapshot") { return { installed, totalModels: 0, categories: [], groups: installed
            ? [{ id: "basic", name: "Basic", entries: [] }, { id: "sources", name: "Sources", entries }] : [] }; }
          if (command === "component_preview")
          {
            const kind = args.id === "fixture-voltage" ? "VG" : "IG";
            return { symbol, part: { id: 1, kind, value: "0", label: kind + "1", rotation: "None", mirrored: false,
              hidden: false, locked: false, at: { x: 0, y: 0 }, pins: [{ name: "+", offset: { x: 0, y: 0 } }, { name: "-", offset: { x: 5, y: 0 } }] } };
          }
          if (command === "place_component" && args.id) { placements.push(args.id); }
          if (command === "edit" && args.edit?.type === "place") { placements.push(args.edit.kind); }
          return structuredClone(state);
        } },
      });
    }, { empty: emptySnapshot, installed, symbol });
    await page.goto("/");
    await page.getByLabel("Component group").selectOption({ label: "Sources" });
    const placed = () => page.evaluate(() => (window as unknown as { placements: string[] }).placements);
    for (const [index, source] of ["voltage", "current"].entries())
    {
      await page.locator(`.palette [data-component-id="id_component_${source}_generator"]`).click();
      if (installed)
      {
        await expect(page.getByLabel("Component symbol preview")).toBeVisible();
        await page.getByRole("button", { name: "Place component", exact: true }).click();
      }
      else { await expect(page.locator(".status-bar")).toContainText("Place " + source + " generator"); }
      await page.locator(".schematic").click({ position: { x: 250 + index * 120, y: 180 } });
      await expect.poll(placed).toHaveLength(index + 1);
    }
    expect(await placed()).toEqual(installed ? ["fixture-voltage", "fixture-current"] : ["VG", "IG"]);
  });
}
