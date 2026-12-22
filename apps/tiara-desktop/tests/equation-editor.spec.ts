import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("the standalone editor opens equation files without losing edits on cancellation or failure", async ({ page }) =>
{
  await mockTauri(page, (snapshot) =>
  {
    const sources = ["R = 1k\nI = 2m", null, new Error("Invalid equation encoding"), "P = 4mW"];
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string) =>
    {
      switch (command)
      {
        case "snapshot": return snapshot;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "current_symbolic_expression": return "A(s)";
        case "open_equation_document": {
          const next = sources.shift();
          if (next instanceof Error) { throw next; }
          return next ?? null;
        }
        default: return null;
      }
    } } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const editor = page.getByRole("dialog", { name: "Equation Editor" });
  const source = editor.getByRole("textbox", { name: "Equation source" });
  const open = editor.getByRole("button", { name: "Open…" });
  const confirm = page.getByRole("dialog", { name: "Discard equation changes?" });

  await open.click();
  await expect(source).toHaveValue("R = 1k\nI = 2m");
  await source.fill("R = 2k");
  await source.press("Control+o");
  await confirm.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(source).toHaveValue("R = 2k");

  await open.click();
  await confirm.getByRole("button", { name: "Discard and open" }).click();
  await expect(open).toBeEnabled();
  await expect(source).toHaveValue("R = 2k");
  await open.click();
  await confirm.getByRole("button", { name: "Discard and open" }).click();
  await expect(editor.getByRole("alert")).toContainText("Invalid equation encoding");
  await expect(source).toHaveValue("R = 2k");

  await open.click();
  await confirm.getByRole("button", { name: "Discard and open" }).click();
  await expect(source).toHaveValue("P = 4mW");
  await editor.getByRole("button", { name: "New", exact: true }).click();
  await expect(confirm).toHaveCount(0);
  await expect(source).toHaveValue("");
  await source.fill("x old + y");
  await source.evaluate((element: HTMLTextAreaElement) => element.setSelectionRange(2, 5));
  await editor.getByRole("button", { name: "Insert current result", exact: true }).click();
  await expect(source).toHaveValue("x A(s) + y");
  await source.press("!");
  await expect(source).toHaveValue("x A(s)! + y");
});

test("Save and Save As checkpoint only a successful standalone equation write", async ({ page }) =>
{
  await mockTauri(page, (snapshot) =>
  {
    const equationWrites: string[] = [];
    const schematicSaves: string[] = [];
    Object.assign(window, { equationWrites, schematicSaves, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args?: { source: string }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "save_equation_document": {
            equationWrites.push(args?.source ?? "");
            if (equationWrites.length === 1) { return false; }
            if (equationWrites.length === 2) { throw new Error("The equation file could not be written"); }
            return new Promise<boolean>((resolve) => Object.assign(window, { finishEquationSave: () => resolve(true) }));
          }
          case "save_document": schematicSaves.push(command); return snapshot;
          default: return null;
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const editor = page.getByRole("dialog", { name: "Equation Editor" });
  const source = editor.getByRole("textbox", { name: "Equation source" });
  const save = editor.getByRole("button", { name: "Save", exact: true });
  const saveAs = editor.getByRole("button", { name: "Save As…" });
  const newDocument = editor.getByRole("button", { name: "New", exact: true });
  const confirm = page.getByRole("dialog", { name: "Discard equation changes?" });
  const text = "R = 4Ω\nI = 2m";
  await source.fill(text);

  await save.click();
  await expect(save).toBeEnabled();
  await newDocument.click();
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Cancel", exact: true }).click();

  await editor.getByRole("button", { name: "View", exact: true }).click();
  const preview = editor.locator("pre");
  await saveAs.click();
  await expect(editor.getByRole("alert")).toContainText("could not be written");
  await expect(preview).toHaveText(text);
  await newDocument.click();
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Cancel", exact: true }).click();

  await preview.press("Control+Shift+s");
  await expect(editor.getByRole("status")).toHaveText("Saving equation…");
  await expect(save).toBeDisabled();
  await expect(newDocument).toBeDisabled();
  await page.evaluate(() => (window as unknown as { finishEquationSave: () => void }).finishEquationSave());
  await expect(editor.getByRole("status")).toHaveText("View mode");
  await expect(preview).toHaveText(text);
  await expect(editor.getByRole("alert")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { equationWrites: string[] }).equationWrites)).toEqual([text, text, text]);
  expect(await page.evaluate(() => (window as unknown as { schematicSaves: string[] }).schematicSaves)).toEqual([]);
  await newDocument.click();
  await expect(confirm).toHaveCount(0);
  await expect(source).toHaveValue("");
});
