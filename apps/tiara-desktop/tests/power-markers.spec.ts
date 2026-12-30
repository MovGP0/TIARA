import { expect, test } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Edit, type Part } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("draft net labels remain upright and editable independently of the component reference", async ({ page }) =>
{
  const parts: Part[] = [
    { id: 1, kind: "PowerRail", label: "P1", value: "VCC", at: { x: 14, y: 12 }, rotation: "None", mirrored: false,
      hidden: false, locked: false, pins: [{ name: "1", offset: { x: 0, y: 0 } }] },
    { id: 2, kind: "GND", label: "GND1", value: "", at: { x: 14, y: 23 }, rotation: "Quarter", mirrored: true,
      hidden: false, locked: false, pins: [{ name: "0", offset: { x: 0, y: 0 } }] },
  ];
  await mockTauri(page, ({ snapshot, analysis }) => {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit?: Edit } = {}) => {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "edit" && args.edit?.type === "value") {
          snapshot.parts[args.edit.id - 1].value = args.edit.value;
        }
        if (command === "edit" && args.edit?.type === "select") { snapshot.selected = args.edit.id === null ? [] : [args.edit.id]; }
        if (command === "component_properties") {
          return { session: "a1", part: snapshot.parts[snapshot.selected[0] - 1], value_editor: { kind: "plain" } };
        }
        return structuredClone(snapshot);
      },
    } });
  }, { snapshot: { ...emptySnapshot, interactiveOwner: "a:[]", parts, selected: [1] }, analysis: emptyAnalysis });
  await page.goto("/");
  const groups = page.getByLabel("Component group");
  for (const group of ["Power", "Ground"]) {
    await groups.selectOption({ label: group });
    const panel = page.getByLabel("Component library panel");
    await expect(panel.locator(".unknown-symbol")).toHaveCount(0);
    if (process.env.TIARA_RAIL_SCREENSHOTS) {
      const bounds = await panel.boundingBox();
      const last = await panel.locator(".palette button").last().boundingBox();
      if (!bounds || !last) { throw new Error("Missing component panel"); }
      await page.screenshot({ clip: { ...bounds, height: last.y + last.height - bounds.y + 8 },
        path: process.env.TIARA_RAIL_SCREENSHOTS + "/" + group.toLowerCase() + ".png" });
    }
  }
  const part = page.locator('[data-part-id="1"]');
  const ground = page.locator('[data-part-id="2"]');
  const properties = page.getByRole("complementary", { name: "Properties panel" });
  const value = properties.getByLabel("Value (net label)");
  await expect(part.locator("text")).toHaveText(["VCC"]);
  await expect(ground.locator("text")).toHaveText(["GND"]);
  await expect(ground.locator(".part-label")).toHaveAttribute("text-anchor", "end");
  await expect(value).toHaveValue("VCC");
  await value.fill("+3V3");
  await value.press("Enter");
  await expect(part.locator("text")).toHaveText(["+3V3"]);
  await expect(properties.getByLabel("Reference", { exact: true })).toHaveValue("P1");
  if (process.env.TIARA_RAIL_SCREENSHOTS) {
    const title = await properties.locator(".property-title").boundingBox();
    const reference = await properties.locator(".component-reference").boundingBox();
    if (!title || !reference) { throw new Error("Missing rail properties"); }
    await page.screenshot({ clip: { ...title, height: reference.y + reference.height - title.y + 12 },
      path: process.env.TIARA_RAIL_SCREENSHOTS + "/value.png" });
  }
  await ground.click();
  await expect(value).toHaveValue("GND");
  await value.fill("AGND");
  await value.press("Enter");
  await expect(ground.locator("text")).toHaveText(["AGND"]);
  await properties.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Reference", { exact: true })).toHaveValue("GND1");
  await expect(dialog.getByLabel("Value (net label)")).toHaveValue("AGND");
});
