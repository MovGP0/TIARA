import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const divider = "Edited divider\nVdrive in 0 AC 1\nR1 in out 1k\nR2 out 0 1k\n.end";

for (const [menu, kind, title] of [
  ["MIACMultisineAnalysis", "acMultisine", "AC Multisine Analysis"],
  ["MIACVectorDiagram", "acVectorDiagram", "Phasor Diagram"],
  ["MIACTimeFunction", "acTimeFunction", "AC Time Function"],
] as const)
{
  test(title + " binds the edited netlist, rejects diagnostics and drops stale results", async ({ page }) =>
  {
    await mockTauri(page, ({ empty, text, expected }) =>
    {
      const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
        documents: [{ id: "a", name: "Circuit", modified: false }] };
      const info = {
        session: "one", revision: 1, generation: 4, pendingAction: null, openReady: false, warningsVisible: true,
        fileName: "edited.cir", modified: false, readOnly: false, text: "Broken\nR1 a 0",
        selection: { start: 0, end: 0 }, selectionMode: "normal",
        search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} },
      };
      let solved = false;
      Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
        invoke: async (method: string, args: Record<string, unknown> = {}) =>
        {
          if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
          if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
          if (method !== "netlist_editor_dialog") { return snapshot; }
          const action = args.action as { type: string; session: string; revision: number; command: {
            type: string; text: string; generation: number; request: { family: string; settings: Record<string, unknown> };
          } };
          if (action.type !== "change") { return { ...info }; }
          if (action.session !== info.session || action.revision !== info.revision) { throw new Error("Wrong session"); }
          info.revision++;
          const command = action.command;
          if (command.type === "text") { info.text = command.text; info.modified = true; return { ...info }; }
          if (command.type !== "analyze" || command.request.family !== "harmonic"
            || command.request.settings.kind !== expected || command.text !== info.text || command.generation !== info.generation)
          { throw new Error("Wrong command or draft"); }
          if (command.text !== text) { return { ...info, selection: { start: 7, end: 9 }, compilation: { success: false, message: "Missing resistance on R1" } }; }
          const settings = command.request.settings;
          const data = { ...settings, nodes: ["in", "out"], sources: ["Vdrive"], result: null as unknown };
          const stale = solved;
          if (Object.keys(settings).length === 1)
          {
            if (expected === "acMultisine") { Object.assign(data, { startFrequency: "1k", endFrequency: "4k", points: "4",
              amplitude: "10m", sweepType: "linear", cycles: 2, settling: "1m", startingPoint: "calculateOperatingPoint" }); }
          }
          else
          {
            if (expected === "acMultisine")
            {
              if (settings.source !== "Vdrive" || settings.output !== "out" || settings.amplitude !== "20m"
                || settings.cycles !== 2 || settings.impulseWidth !== null) { throw new Error("Wrong multisine setup"); }
              data.result = { type: "response", rows: [1, 2, 3, 4].map(k => [k * 1000, 0.5, 0]) };
            }
            else
            {
              if (settings.frequency !== "2k") { throw new Error("Wrong frequency"); }
              if (expected === "acTimeFunction" && settings.cycles !== 3) { throw new Error("Wrong cycles"); }
              data.result = expected === "acVectorDiagram" ? { type: "phasors", frequency: 2000, vectors: [
                { name: "V(out)", amplitude: 0.5, unit: "V", phase: 0, real: 0.5, imaginary: 0 },
              ] } : { type: "waveforms", frequency: 2000, columns: ["Time [s]", "V(out) [V]"],
                rows: Array.from({ length: 385 }, (_, i) => [i / 256000, 0.5 * Math.cos(i * Math.PI / 64)]) };
            }
            solved = true;
          }
          return { ...info, generation: stale ? 5 : 4, compilation: { success: true, message: "Ready", transfer: { type: "harmonic", data } } };
        },
      } });
    }, { empty: emptySnapshot, text: divider, expected: kind });
    await page.goto("/");
    await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
    await page.locator('[data-command-id="mnSPiceEditor"]').click();
    const source = page.getByLabel("Netlist source", { exact: true });
    const dialog = page.getByRole("dialog", { name: title, exact: true });
    async function open()
    {
      await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
      await page.locator('[data-command-id="MIACAnalysis"]').hover();
      await page.locator('[data-command-id="' + menu + '"]').click();
    }
    await open();
    await expect(page.getByText("Missing resistance on R1")).toBeVisible();
    await expect(dialog).toHaveCount(0);
    await source.fill(divider);
    await open();
    if (kind === "acMultisine")
    {
      await expect(dialog.getByLabel("Voltage source")).toHaveValue("Vdrive");
      await dialog.getByLabel("Output node").selectOption("out");
      await dialog.getByLabel("Peak amplitude").fill("20m");
    }
    else
    {
      await dialog.getByLabel("Frequency").fill("2k");
      if (kind === "acTimeFunction") { await dialog.getByLabel("Cycles").fill("3"); }
    }
    await dialog.getByRole("button", { name: "Run" }).click();
    if (kind === "acVectorDiagram")
    {
      await expect(dialog.locator("[data-vector-index]")).toHaveCount(1);
      await expect(dialog.getByLabel("Complex phasor vectors")).toBeVisible();
    }
    else if (kind === "acMultisine")
    {
      await expect(dialog.getByRole("img", { name: "Gain [V/V]" })).toBeVisible();
      await expect(dialog.getByRole("img", { name: "Phase [°]" })).toBeVisible();
    }
    else { await expect(dialog.getByRole("img", { name: "Analysis curves" })).toBeVisible(); }
    await dialog.getByRole("button", { name: "Table" }).click();
    await expect(dialog.locator('td[title="0.5"]').first()).toBeVisible();
    await dialog.getByRole("button", { name: "Settings" }).click();
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText("The analysis result does not belong to this editor revision.")).toBeVisible();
    await expect(source).toHaveValue(divider);
  });
}
