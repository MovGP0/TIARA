import { expect, test, type Page } from "@playwright/test";
import { readFile } from "node:fs/promises";
import type { FilterPreview, FilterSpec } from "../src/filter-design/settings";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

interface State
{
  websites: string[];
  requests: FilterSpec[];
  created: FilterSpec[];
  release: () => void;
}

const defaults: FilterSpec = {
  selectivity: "lowpass", approximation: "butterworth", realisation: "passive", seriesFirst: true,
  passDb: 3, stopDb: 50, edges: [10000, 100000], resistance: 1000, capacitance: 1e-9, startHz: 1000, stopHz: 1000000,
};
const netlist = "Filter\nV1 in 0 DC 0 AC 2\nR1 in out 1000\nR2 out 0 1000\n.END\n";

async function open(page: Page, fail = false)
{
  await mockTauri(page, ({ empty, netlist, fail }) =>
  {
    const documents = [{ id: "original", name: "Original", modified: true }];
    const state: State = { websites: [], requests: [], created: [], release: () => {} };
    const sheet = { ...empty, documents, name: "Original", documentId: "original", modified: true };
    Object.assign(window, { isTauri: true, filterState: state, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { spec: FilterSpec; website: string }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_website") { state.websites.push(args.website); return; }
        if (command === "create_filter_schematic")
        {
          state.created.push(args.spec);
          if (fail) { throw new Error("Cannot open another draft."); }
          documents.push({ id: "generated", name: "Filter", modified: true });
          return { ...sheet, documentId: "generated", name: "Filter" };
        }
        if (command !== "check_filter_design") { return structuredClone(sheet); }
        const { spec } = args;
        state.requests.push(spec);
        if (spec.startHz > spec.edges[0]) { throw new Error("Sweep must cover all band edges."); }
        if (spec.passDb === 4) { await new Promise<void>(resolve => { state.release = resolve; }); }
        const edges = spec.edges.map((hz, index) => ({ hz, db: index ? -60 : -3, phase: index ? 100 : -135 }));
        const points = [{ hz: spec.startHz, db: 0, phase: 0 }, ...edges, { hz: spec.stopHz, db: -120, phase: 90 }];
        return { order: 3, drive: 2, load: 1000, points, edges, parts: [{ name: "R1", value: "1000" }], netlist } satisfies FilterPreview;
      },
    } });
  }, { empty: emptySnapshot, netlist, fail });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await expect(page.locator('[data-command-id="mnFilterDesignNew"]')).toHaveCount(0);
  const item = page.locator('[data-command-id="FilterDesign1"]');
  await expect(item).toContainText("Shift+Ctrl+F");
  await item.click();
  const dialog = page.getByRole("dialog", { name: "Filter Design" });
  await expect(dialog.getByLabel("Selectivity")).toBeFocused();
  return dialog;
}

function calls(page: Page, key: "created" | "requests" | "websites")
{
  return page.evaluate(key => (window as unknown as { filterState: State }).filterState[key], key);
}

test("Check previews the response and SPICE file, Build creates a separate editable tab", async ({ page }) =>
{
  const dialog = await open(page);
  const build = dialog.getByRole("button", { name: "Build" });
  await expect(build).toBeDisabled();
  await dialog.getByRole("button", { name: "Check" }).click();
  await expect(dialog.getByRole("img", { name: /Magnitude/ })).toBeVisible();
  expect(await calls(page, "requests")).toEqual([defaults]);
  await expect(dialog.getByRole("row").nth(1).getByRole("cell")).toHaveText(["Pass", "10 kHz", "-3.00 dB", "-135.00°"]);
  await expect(dialog.getByText("Order 3")).toBeVisible();
  await dialog.getByRole("button", { name: "Components" }).click();
  await expect(dialog.getByRole("cell")).toHaveText(["R1", "1000"]);
  await dialog.getByRole("button", { name: "SPICE" }).click();
  await expect(dialog.locator('pre[data-language="spice"]')).toContainText("V1 in 0 DC 0 AC 2");
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Download .cir" }).click();
  const download = await saving;
  expect(download.suggestedFilename()).toBe("filter.cir");
  expect(await readFile(await download.path(), "utf8")).toBe(netlist);
  expect(await calls(page, "created")).toEqual([]);
  await build.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([defaults]);
  await expect(page.getByRole("tab", { name: /Filter/ })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("tab", { name: /Original/ }).click();
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
});

test("Cancel and the shortcut retain custom inputs, Help uses the filter article", async ({ page }) =>
{
  const dialog = await open(page);
  await page.keyboard.press("F1");
  await dialog.getByRole("button", { name: "Help" }).click();
  expect(await calls(page, "websites")).toEqual(["filterDesign", "filterDesign"]);
  await dialog.getByLabel("Selectivity").selectOption("highpass");
  await expect(dialog.getByLabel("Pass edge")).toHaveValue("100k");
  await dialog.getByLabel("Selectivity").selectOption("bandstop");
  await expect(dialog.getByLabel("Stop 1 edge")).toHaveValue("20k");
  await dialog.getByLabel("Selectivity").selectOption("bandpass");
  await dialog.getByLabel("Approximation").selectOption("chebyshev");
  await dialog.getByLabel("Realisation").selectOption("active");
  await dialog.getByLabel("First branch").selectOption("shunt");
  await dialog.getByLabel("Gyrator capacitance").fill("3.3 nF");
  await dialog.getByLabel("Stop 1 edge").fill("2 kHz");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Control+Shift+f");
  await expect(dialog.getByLabel("Stop 1 edge")).toHaveValue("2 kHz");
  await dialog.getByLabel("Stop 1 edge").press("Enter");
  await expect(dialog.getByRole("img")).toBeVisible();
  expect(await calls(page, "requests")).toEqual([{ ...defaults, selectivity: "bandpass", approximation: "chebyshev",
    realisation: "active", seriesFirst: false, edges: [2000, 20000, 40000, 100000], capacitance: 3.3e-9 }]);
  await page.setViewportSize({ width: 390, height: 640 });
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await dialog.getByRole("button", { name: "Reset" }).click();
  await expect(dialog.getByLabel("Selectivity")).toHaveValue("lowpass");
  await expect(dialog.getByRole("button", { name: "Build" })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([]);
});

test("elliptic and inverse Chebyshev are checked with the selected realisation", async ({ page }) =>
{
  const dialog = await open(page);
  const family = dialog.getByLabel("Approximation");
  const mode = dialog.getByLabel("Realisation");
  const check = dialog.getByRole("button", { name: "Check", exact: true });
  await expect(family.locator('option[value="inversechebyshev"]')).toHaveCount(0);
  await family.selectOption("elliptic");
  await check.click();
  await expect(dialog.getByRole("img")).toBeVisible();
  await mode.selectOption("active");
  await family.selectOption("inversechebyshev");
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save settings" }).click();
  const saved = await saving;
  await mode.selectOption("passive");
  await expect(family).toHaveValue("butterworth");
  await expect(dialog.getByRole("button", { name: "Build" })).toBeDisabled();
  const file = dialog.getByLabel("Filter settings file");
  await file.setInputFiles({ name: "filter.json", mimeType: "application/json", buffer: await readFile(await saved.path()) });
  await expect(mode).toHaveValue("active");
  await expect(family).toHaveValue("inversechebyshev");
  await check.click();
  await expect(dialog.getByRole("img")).toBeVisible();
  expect(await calls(page, "requests")).toEqual([{ ...defaults, approximation: "elliptic" },
    { ...defaults, approximation: "inversechebyshev", realisation: "active" }]);
});

test("a late result cannot revive an invalidated design after a failed check", async ({ page }) =>
{
  const dialog = await open(page);
  const check = dialog.getByRole("button", { name: "Check", exact: true });
  const loss = dialog.getByLabel("Passband loss");
  await loss.fill("bad");
  await check.click();
  await expect(dialog.getByRole("alert")).toContainText("Passband loss");
  expect(await calls(page, "requests")).toEqual([]);
  await loss.fill("4");
  await check.click();
  await expect.poll(() => calls(page, "requests")).toEqual([{ ...defaults, passDb: 4 }]);
  await dialog.getByLabel("Sweep start").fill("20k");
  await check.click();
  await expect(dialog.getByRole("alert")).toContainText("Sweep must cover all band edges");
  await page.evaluate(() => (window as unknown as { filterState: State }).filterState.release());
  await expect(dialog.getByRole("button", { name: "Build" })).toBeDisabled();
  await expect(dialog.getByRole("img")).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([]);
});

test("settings round trip, unsuitable files preserve the current design, failed Build keeps the preview", async ({ page }) =>
{
  const dialog = await open(page, true);
  await dialog.getByLabel("Source resistance").fill("50 Ω");
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save settings" }).click();
  const saved = await saving;
  expect(saved.suggestedFilename()).toBe("filter.json");
  await dialog.getByRole("button", { name: "Reset" }).click();
  const file = dialog.getByLabel("Filter settings file");
  await file.setInputFiles({ name: "filter.json", mimeType: "application/json", buffer: await readFile(await saved.path()) });
  await expect(dialog.getByLabel("Source resistance")).toHaveValue("50 Ω");
  await file.setInputFiles({ name: "bad.json", mimeType: "application/json", buffer: Buffer.from('{"format":"tiara-filter-1","settings":{}}') });
  await expect(dialog.getByRole("alert")).toContainText("Choose a TIARA filter");
  await expect(dialog.getByLabel("Source resistance")).toHaveValue("50 Ω");
  await dialog.getByRole("button", { name: "Check" }).click();
  await dialog.getByRole("button", { name: "Build" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot open another draft");
  await expect(dialog.getByRole("img")).toBeVisible();
  await dialog.getByLabel("Source resistance").fill("100");
  await expect(dialog.getByRole("button", { name: "Build" })).toBeDisabled();
  await expect(dialog.getByRole("img")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
});
