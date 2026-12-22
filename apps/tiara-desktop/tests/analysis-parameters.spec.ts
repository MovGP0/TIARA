import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import type { AnalysisParameterAction, ParameterRow } from "../src/analysis-parameters/types";

test("Analysis Parameters stages typed rows, restores defaults and remembers the full view", async ({ page }) =>
{
  await mockTauri(page, (document) =>
  {
    const fixtures: ParameterRow[] = [
      { slot: 1, caption: "Temperature of environment [C]", kind: "real", allPosition: 1, mainPosition: 1, value: "27", defaultValue: "27" },
      { slot: 23, caption: "TR maximum time step [s]", kind: "real", allPosition: 31, mainPosition: 2, value: "10G", defaultValue: "10G" },
      { slot: 41, caption: "Operating point with initial conditions", kind: "boolean", allPosition: 21, mainPosition: null, value: "0", defaultValue: "0" },
      { slot: 45, caption: "Harmonic balance initial guess mode", kind: "choice", allPosition: 36, mainPosition: null, value: "3", defaultValue: "3" },
    ];
    let rows = fixtures;
    let description = "Default analysis parameters.";
    let session = 0;
    let modified = false;
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "open_analysis_parameters")
      {
        return { session: String(++session), rows, description, defaultDescription: "Default analysis parameters." };
      }
      if (command === "change_analysis_parameters")
      {
        expectSession(args.session);
        const action = args.action as AnalysisParameterAction;
        if (action.type === "accept")
        {
          if (action.values[1] === "invalid") { throw new Error("TR maximum time step requires a number"); }
          rows = rows.map((row, index) => ({ ...row, value: action.values[index] }));
          description = action.description;
          modified = true;
        }
        return { ...document, modified };
      }
      if (command === "analysis_status") { return { sources: [], canRepeat: false, helpAvailable: false }; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      return structuredClone(document);
    } } });
    function expectSession(id: unknown) { if (id !== String(session)) { throw new Error("Session expired"); } }
  }, emptySnapshot);
  await page.goto("/");
  const dialog = page.getByRole("dialog", { name: "Analysis Parameters" });
  async function open()
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="SetParameters"]').click();
    await expect(dialog).toBeVisible();
  }
  async function command(id: string)
  {
    await dialog.getByRole("menuitem", { name: "…", exact: true }).click();
    await dialog.locator(`[data-command-id="parameterCommand:${id}"]`).click();
  }
  await open();
  await expect(dialog.getByRole("combobox")).toHaveCount(0);
  await command("viewAll");
  await expect(dialog.getByRole("combobox")).toHaveCount(2);
  const timestep = dialog.getByLabel("TR maximum time step [s]", { exact: true });
  const startup = dialog.getByRole("combobox", { name: "Operating point with initial conditions", exact: true });
  const guess = dialog.getByRole("combobox", { name: "Harmonic balance initial guess mode", exact: true });
  const description = dialog.getByRole("textbox", { name: "Description", exact: true });
  await expect(guess.locator("option:checked")).toHaveText("2");
  await timestep.fill("invalid");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("requires a number");
  await timestep.fill("10n");
  await startup.selectOption({ label: "Yes" });
  await guess.selectOption({ label: "0" });
  await description.fill("Accepted settings");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await open();
  await expect(timestep).toHaveValue("10n");
  await expect(startup).toHaveValue("1");
  await expect(guess).toHaveValue("1");
  await command("tinaDefault");
  await expect(timestep).toHaveValue("10G");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await open();
  await expect(timestep).toHaveValue("10n");
  await expect(description).toHaveValue("Accepted settings");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.reload();
  await open();
  await expect(dialog.getByRole("combobox")).toHaveCount(2);
});
