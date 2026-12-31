import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { GlobalParameterAction } from "../src/global-parameters/types";
import { emptySnapshot, type SheetNote } from "../src/types";

async function open(page: Page)
{
  await mockTauri(page, state =>
  {
    let rows = [
      { id: "row-0", name: "Supply", value: "12", visible: true },
      { id: "row-1", name: "Bias", value: "Supply/2", visible: true },
    ];
    let session = 0;
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: {
        attached?: number; action?: GlobalParameterAction; edit?: { type: string; id: number };
      } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "edit" && args.edit?.type === "select") { state.selected = [args.edit.id]; }
        if (command === "open_global_parameters")
        {
          if ("attached" in args && args.attached !== 13) { throw new Error("Unexpected attachment"); }
          const menu = args.attached == null;
          return { session: String(++session), attached: args.attached, lockedNames: [], canApply: true, canPlace: menu,
            rows: rows.map(row => ({ ...row, visible: menu || row.visible })) };
        }
        if (command === "change_global_parameters")
        {
          const action = args.action!;
          if (action.type === "cancel") { return { changed: false, closed: true, document: null, results: [] }; }
          rows = action.rows;
          const hidden = rows.filter(row => !row.visible).map(row => row.name);
          const lines = rows.filter(row => row.visible).map(row => row.name + "=" + row.value);
          if (hidden.length) { lines.push("@ Configuration begin" + hidden.join(",") + ",.@ Configuration end"); }
          const note: SheetNote = {
            id: 13, kind: "Text", purpose: "GlobalParameters", text: lines.join("\n"),
            at: action.type === "place" ? action.at : state.notes[0].at,
            nativeText: {
              mode: 2, subGrid: [0, 0], fontFamily: "Arial", fontColor: 0x00800080, fontSize: 13, fontStyle: 1,
              symbolFont: "Symbol", border: true, borderStyle: "dotted", background: 0xffffff,
              lineAttributes: lines.map(() => 0),
            },
          };
          state.notes = [note];
          state.modified = true;
          return { changed: true, closed: true, document: structuredClone(state), results: [] };
        }
        return structuredClone(state);
      },
    } });
  }, { ...emptySnapshot, format: "tsc", name: "Divider.tsc", documentId: "divider", interactiveOwner: "divider:[]" });
  await page.goto("/");
  await expect(page.getByRole("application", { name: "Schematic sheet" })).toBeVisible();
}

async function menu(page: Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="mnSetGlobalParameters"]').click();
}

test("native parameter text keeps its style and edits visibility per annotation", async ({ page }) =>
{
  await open(page);
  await menu(page);
  const dialog = page.getByRole("dialog", { name: "Global Parameter Editor" });
  const place = dialog.getByRole("button", { name: "Add to schematic" });
  const first = dialog.getByLabel("Show parameter 1");
  const second = dialog.getByLabel("Show parameter 2");
  await second.uncheck();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/parameters-place.png" });
  }
  await place.click();
  const note = page.locator('[data-note-id="13"]');
  await expect(note.locator("tspan")).toHaveText(["Supply=12"]);
  await expect(note.locator("text")).toHaveCSS("fill", "rgb(128, 0, 128)");
  await expect(note.locator("[data-native-text-frame]")).toHaveAttribute("stroke-dasharray", "1 2");
  await note.locator("tspan").dblclick();
  await expect(first).toBeChecked();
  await expect(second).not.toBeChecked();
  await expect(place).toHaveCount(0);
  await second.check();
  await first.uncheck();
  await dialog.getByLabel("Parameter value 1").fill("15");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/parameters-edit.png" });
  }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(note.locator("tspan")).toHaveText(["Bias=Supply/2"]);
  const inspector = page.locator(".annotation-properties");
  await expect(inspector).toContainText("Bias=Supply/2");
  await expect(inspector).not.toContainText("Configuration");
  await inspector.getByRole("button", { name: "Edit parameters" }).click();
  await expect(first).not.toBeChecked();
  await expect(dialog.getByLabel("Parameter value 1")).toHaveValue("15");
  await dialog.getByRole("button", { name: "Cancel" }).click();

  // The Analysis menu stays unattached even when the annotation is selected.
  await menu(page);
  await expect(first).toBeChecked();
  await expect(place).toBeEnabled();
});

test("an annotation with every row hidden can still be reopened and restored", async ({ page }) =>
{
  await open(page);
  await menu(page);
  const dialog = page.getByRole("dialog", { name: "Global Parameter Editor" });
  await dialog.getByLabel("Show parameter 1").uncheck();
  await dialog.getByLabel("Show parameter 2").uncheck();
  await dialog.getByRole("button", { name: "Add to schematic" }).click();
  const note = page.locator('[data-note-id="13"]');
  await expect(note.locator("text")).toHaveCount(0);
  await note.locator("[data-annotation-hit]").dblclick();
  await expect(dialog.getByLabel("Show parameter 1")).not.toBeChecked();
  await dialog.getByLabel("Show parameter 2").check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(note.locator("tspan")).toHaveText(["Bias=Supply/2"]);
});
