import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("Network Analysis keeps scalar diagrams while switching to the full Smith matrix", async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const snapshot = { ...empty, documentId: "smith", interactiveOwner: "smith:1", format: "tsm", access: "edit",
      parts: [{ id: 1, kind: "NetworkAnalyzer", label: "VNA1", value: "", at: { x: 12, y: 8 },
        rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
    const requests: unknown[] = [];
    Object.assign(window, { isTauri: true, __requests: requests, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { request: { settings: { smith?: boolean } } }) =>
      {
        if (command === "analysis_status") { return { sources: [], canRepeat: false, helpAvailable: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command !== "analysis_run") { return structuredClone(snapshot); }
        const config = args.request.settings;
        requests.push(config);
        if (config.smith)
        {
          return { id: "smith-1", title: "Network Analysis", summary: "2 samples", engine: "Built-in solver", domain: "smith",
            table: { columns: ["Frequency [Hz]", "Re S11", "Im S11", "Re S12", "Im S12", "Re S21", "Im S21", "Re S22", "Im S22"],
              rows: [[1000, 0, 0, 1, 0, 1, 0, 0, 0], [2000, 0, 0, 0, -1, 0, -1, 0, 0]] },
            plots: [{ title: "Smith", xLabel: "Real", yLabel: "Imaginary", logarithmic: false,
              curves: ["S11", "S22"].map(name => ({ name, points: [[0, 0], [0, 0]] })) }] };
        }
        return { id: "ac-2", title: "Network Analysis", summary: "Magnitude", engine: "Built-in solver", domain: "frequency",
          table: { columns: ["frequency", "H(S12)", "P(S12)"], rows: [[1000, 1, 0], [2000, 1, -90]] }, plots: [] };
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const open = async () =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="ACAnalysis"]').hover();
    await page.locator('[data-command-id="NetworkAnalysisMnu"]').click();
  };
  await open();
  const dialog = page.getByRole("dialog", { name: "Network Analysis", exact: true });
  const mode = dialog.getByLabel("Mode");
  const pair = dialog.getByLabel("Port pair");
  const smith = dialog.getByLabel("Smith chart only");
  const bode = dialog.getByLabel("Bode");
  const reference = dialog.getByLabel("Reference (Ω)", { exact: true });
  await pair.selectOption("1");
  await bode.uncheck();
  await smith.check();
  await expect(pair).toBeDisabled();
  await expect(bode).toHaveCount(0);
  await mode.selectOption("z");
  await expect(smith).toHaveCount(0);
  await expect(pair).toBeEnabled();
  await mode.selectOption("s");
  await expect(smith).not.toBeChecked();
  await reference.fill("75");
  await dialog.getByLabel("End (Hz)").fill("2k");
  await dialog.getByLabel("Points").fill("2");
  await smith.check();
  const folder = process.env.TIARA_CURSOR_SCREENSHOTS;
  if (folder) { await dialog.screenshot({ path: folder + "/smith-analysis.png" }); }
  await reference.press("Enter");
  await expect(dialog).toHaveCount(0);
  const requests = () => page.evaluate(() => (window as unknown as { __requests: unknown[] }).__requests);
  await expect.poll(requests).toMatchObject([{ kind: "network", analyzer: "VNA1", mode: "s", smith: true, reference: "75",
    sweep: { diagrams: [], points: "2" } }]);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  if (await results.isVisible()) { await results.getByRole("button", { name: "Close Analysis results" }).click(); }
  await open();
  await expect(smith).toBeChecked();
  await smith.uncheck();
  await expect(pair).toHaveValue("1");
  await expect(bode).not.toBeChecked();
  await reference.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("Choose at least one diagram");
  await bode.check();
  await reference.press("Enter");
  await expect(dialog).toHaveCount(0);
  const scalar = (await requests())[1];
  expect(scalar).toMatchObject({ kind: "network", mode: "s", entry: 1, sweep: { diagrams: ["bode"] } });
  expect(scalar).not.toHaveProperty("smith");
});
