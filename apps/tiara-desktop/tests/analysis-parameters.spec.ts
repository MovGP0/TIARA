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
      { slot: 23, caption: "TR maximum time step [s]", kind: "real", allPosition: 31, mainPosition: 8, value: "10G", defaultValue: "10G" },
      { slot: 41, caption: "Operating point with initial conditions", kind: "boolean", allPosition: 21, mainPosition: null, value: "0", defaultValue: "0" },
      { slot: 45, caption: "Harmonic balance initial guess mode", kind: "choice", allPosition: 36, mainPosition: null, value: "3", defaultValue: "3" },
      { slot: 2, caption: "DC absolute current error [A]", kind: "real", allPosition: 2, mainPosition: 2, value: "1n", defaultValue: "1n" },
      { slot: 4, caption: "DC absolute voltage error [V]", kind: "real", allPosition: 4, mainPosition: 3, value: "1u", defaultValue: "1u" },
      { slot: 5, caption: "DC relative error [%]", kind: "real", allPosition: 5, mainPosition: 4, value: "1m", defaultValue: "1m" },
      { slot: 6, caption: "GMIN (minimum conductance) [S]", kind: "real", allPosition: 6, mainPosition: 5, value: "1p", defaultValue: "1p" },
      { slot: 32, caption: "TR maximum value relative error [%]", kind: "real", allPosition: 26, mainPosition: 6, value: "1m", defaultValue: "1m" },
      { slot: 20, caption: "TR truncation error factor [-]", kind: "real", allPosition: 28, mainPosition: 7, value: "7", defaultValue: "7" },
      { slot: 30, caption: "Shunt conductance [S]", kind: "real", allPosition: 40, mainPosition: 9, value: "0", defaultValue: "0" },
      { slot: 31, caption: "Max. no. of saved TR points [-]", kind: "integer", allPosition: 43, mainPosition: 10, value: "1000000", defaultValue: "1000000" },
    ];
    let rows = fixtures;
    let description = "Default analysis parameters.";
    let session = 0;
    let modified = false;
    const requests: string[] = [];
    Object.assign(window, { isTauri: true, requests, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "help_contents") { requests.push(command); return; }
      if (command === "open_analysis_parameters")
      {
        return { session: String(++session), rows, description, defaultDescription: "Default analysis parameters." };
      }
      if (command === "analysis_parameter_preset")
      {
        const request = args.request as { session: string; command: string; values: string[]; description: string };
        expectSession(request.session);
        if (request.command === "saveAs") { return null; }
        if (request.command === "open")
        {
          return { rows: rows.map((row, i) => i === 1 ? { ...row, value: "5n" } : row), description: "Loaded preset" };
        }
        if (request.command === "save" && request.values[1] === "7n" && request.description === "Loaded preset")
        {
          return { rows: rows.map((row, i) => ({ ...row, value: request.values[i] })), description: request.description };
        }
        throw new Error("Wrong preset submission");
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
  const trigger = dialog.getByRole("menuitem", { name: "…", exact: true });
  await trigger.click();
  await expect(dialog.getByRole("menuitem", { name: "Save As...", exact: true })).toBeVisible();
  await trigger.click();
  await expect(dialog.getByRole("menu")).toHaveCount(0);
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
  await timestep.press("F1");
  await dialog.getByRole("button", { name: "Help", exact: true }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { requests: string[] }).requests))
    .toEqual(["help_contents", "help_contents"]);
  await expect(timestep).toHaveValue("10n");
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
  await command("open");
  await expect(timestep).toHaveValue("5n");
  await expect(description).toHaveValue("Loaded preset");
  await timestep.fill("7n");
  await command("saveAs");
  await expect(timestep).toHaveValue("7n");
  await command("save");
  await expect(dialog.getByRole("status")).toHaveText("Preset saved.");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await open();
  await expect(timestep).toHaveValue("10n");
  await expect(description).toHaveValue("Accepted settings");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.reload();
  await open();
  await expect(dialog.getByRole("combobox")).toHaveCount(2);
});
