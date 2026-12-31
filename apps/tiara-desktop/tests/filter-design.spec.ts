import { expect, test, type Page } from "@playwright/test";
import { readFile } from "node:fs/promises";
import type { DtbFilter, FilterPreview, FilterSpec } from "../src/filter-design/settings";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

interface State
{
  websites: string[];
  requests: FilterSpec[];
  created: FilterSpec[];
  exported: FilterSpec[];
  dtbImports: number[][];
  dtbExports: { spec: FilterSpec; original: number[] | null }[];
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
    const state: State = { websites: [], requests: [], created: [], exported: [], dtbImports: [], dtbExports: [], release: () => {} };
    const sheet = { ...empty, documents, name: "Original", documentId: "original", modified: true };
    Object.assign(window, { isTauri: true, filterState: state, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { spec: FilterSpec; website: string; bytes: number[]; original: number[] | null }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_website") { state.websites.push(args.website); return; }
        if (command === "import_filter_dtb")
        {
          state.dtbImports.push(args.bytes);
          if (args.bytes.length < 3) { throw new Error("Truncated DTB section"); }
          if (args.bytes[0] === 0) { await new Promise<void>(resolve => { state.release = resolve; }); }
          const tau = 2 * Math.PI;
          const square = (tau * 1000) ** 2;
          const edges = [250, 980, 1010, 4000];
          const grid = Array.from({ length: 201 }, (_, i) => 10 ** (1 + i / 50));
          const points = [...grid, ...edges].sort((a, b) => a - b).map(hz => {
            const x = (1e6 - hz ** 2) / (3750 * hz);
            return { hz, db: Math.max(-600, 20 * Math.log10(Math.abs(x) / Math.hypot(x, 1))), phase: 0 };
          });
          return {
            encoding: "ADFDc", description: "1 kHz notch filter", order: 2, gain: 1,
            selectivity: "bandstop", approximation: "butterworth", realisation: "passive",
            passDb: 3.5, passDb2: 3.2, stopDb: 36, stopDb2: 40,
            startHz: 10, stopHz: 1e5, edges, points, sections: [[1, 0, square, 1, tau * 3750, square]],
          } satisfies DtbFilter;
        }
        if (command === "export_filter_dtb")
        {
          state.dtbExports.push({ spec: args.spec, original: args.original });
          if (fail) { throw new Error("Cannot encode this DTB"); }
          return args.original ?? [0x41, 0x44, 0x46];
        }
        if (command === "export_filter_macro")
        {
          state.exported.push(args.spec);
          if (fail) { throw new Error("Cannot export this macro"); }
          return JSON.stringify({ terminals: ["IN", "OUT"] });
        }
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
        const nominal = spec.edges.map((hz, index) => ({ hz, db: index ? -60 : -3, phase: index ? 100 : -135 }));
        const targetEdges = spec.amplifier?.type === "standard" ? nominal : undefined;
        const edges = targetEdges ? nominal.map(edge => ({ ...edge, db: edge.db - 1, phase: edge.phase - 5 })) : nominal;
        const points = [{ hz: spec.startHz, db: targetEdges ? 0.000002 : 0, phase: 0 }, ...edges, { hz: spec.stopHz, db: -120, phase: 90 }];
        return { order: 3, drive: 2, load: 1000, points, edges, targetEdges, parts: [{ name: "R1", value: "1000" }], netlist } satisfies FilterPreview;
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

function calls(page: Page, key: "created" | "requests" | "websites" | "exported" | "dtbImports" | "dtbExports")
{
  return page.evaluate(key => (window as unknown as { filterState: State }).filterState[key], key);
}

test("DTB keeps the original coefficients and both band limits separate from TIARA JSON", async ({ page }) =>
{
  const dialog = await open(page);
  const input = dialog.getByLabel("Filter settings file");
  const original = [65, 0, 255, 13, 10];
  const spec = { ...defaults, selectivity: "bandstop", passDb: 3.5, passDb2: 3.2, stopDb: 36, stopDb2: 40,
    startHz: 10, stopHz: 1e5, edges: [250, 980, 1010, 4000] };
  await dialog.getByLabel("Realisation").selectOption("opamp");
  await input.setInputFiles({ name: "notch.DtB", mimeType: "application/octet-stream", buffer: Buffer.from(original) });
  const table = dialog.getByRole("table", { name: "Original DTB coefficients" });
  await expect(table).toBeVisible();
  await expect(dialog.getByText("1 kHz notch filter")).toBeVisible();
  await expect(table.getByRole("cell").nth(5)).toHaveAttribute("title", String(2 * Math.PI * 3750));
  await expect(dialog.getByLabel("Realisation")).toHaveValue("passive");
  await expect(dialog.getByLabel("Passband 2 loss")).toHaveValue("3.2");
  await expect(dialog.getByLabel("Stopband 2 loss")).toHaveValue("40");
  const plot = dialog.getByRole("img", { name: /Magnitude/ });
  await expect(plot.locator("circle")).toHaveCount(4);
  await expect(plot.locator("circle title").first()).toHaveText("250 Hz · -3.01 dB");
  const points = await plot.locator("polyline").getAttribute("points");
  await dialog.getByLabel("Sweep stop").fill("200k");
  await expect(plot.locator("polyline")).toHaveAttribute("points", points!);
  await dialog.getByLabel("Sweep stop").fill("100000");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+Shift+f");
  await expect(table).toBeVisible();
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save DTB" }).click();
  const file = await saving;
  expect(file.suggestedFilename()).toBe("filter.dtb");
  expect(await readFile(await file.path())).toEqual(Buffer.from(original));
  expect(await calls(page, "dtbExports")).toEqual([{ original, spec }]);
  const json = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save settings" }).click();
  const saved = await readFile(await (await json).path());
  const settings = JSON.parse(saved.toString()).settings;
  expect(settings).toMatchObject({ passDb2: "3.2", stopDb2: "40" });
  expect(settings).not.toHaveProperty("dtb");
  const injected = { ...JSON.parse(saved.toString()), settings: { ...settings, dtb: { original: [1, 2, 3] } } };
  await input.setInputFiles({
    name: "untrusted.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(injected)),
  });
  await expect(dialog.getByRole("alert")).toContainText("Choose a TIARA filter");
  await expect(table).toBeVisible();
  await input.setInputFiles({ name: "settings.json", mimeType: "application/json", buffer: saved });
  await expect(table).toHaveCount(0);
  const download = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save DTB" }).click();
  await download;
  expect(await calls(page, "dtbExports")).toEqual([{ original, spec }, { original: null, spec }]);
  await dialog.getByRole("button", { name: "Check" }).click();
  await expect(dialog.getByRole("img")).toBeVisible();
  expect(await calls(page, "requests")).toEqual([spec]);
  await dialog.getByLabel("Selectivity").selectOption("bandpass");
  await expect(dialog.getByLabel("Passband 2 loss")).toHaveCount(0);
  const limit = dialog.getByLabel("Stopband 2 loss");
  await expect(limit).toHaveValue("");
  await expect(limit).toHaveAttribute("placeholder", "36");
  await limit.fill("53");
  await dialog.getByRole("button", { name: "Check" }).click();
  await expect(dialog.getByRole("img")).toBeVisible();
  expect((await calls(page, "requests")).at(-1)).toEqual({ ...defaults, selectivity: "bandpass",
    passDb: 3.5, stopDb: 36, stopDb2: 53, startHz: 10, stopHz: 1e5, edges: [5000, 20000, 40000, 100000] });
});

test("cancelled, invalid and superseded DTB loads leave the active editor intact", async ({ page }) =>
{
  const dialog = await open(page, true);
  const input = dialog.getByLabel("Filter settings file");
  const load = (buffer: Buffer) => input.setInputFiles({ name: "input.DTB", mimeType: "application/octet-stream", buffer });
  const build = dialog.getByRole("button", { name: "Build" });
  await dialog.getByRole("button", { name: "Check" }).click();
  await expect(build).toBeEnabled();
  await input.setInputFiles([]);
  await expect(build).toBeEnabled();
  await load(Buffer.alloc(65537));
  await expect(dialog.getByRole("alert")).toContainText("64 KiB");
  expect(await calls(page, "dtbImports")).toEqual([]);
  await load(Buffer.from([65]));
  await expect(dialog.getByRole("alert")).toContainText("Truncated DTB");
  await dialog.getByRole("button", { name: "Save DTB" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot encode this DTB");
  await expect(dialog.getByRole("img")).toBeVisible();
  await expect(build).toBeEnabled();
  await load(Buffer.from([0, 66, 67]));
  await expect.poll(() => calls(page, "dtbImports")).toEqual([[65], [0, 66, 67]]);
  await dialog.getByLabel("Passband loss").fill("2");
  await page.evaluate(() => (window as unknown as { filterState: State }).filterState.release());
  await expect(dialog.getByLabel("Passband loss")).toHaveValue("2");
  await expect(dialog.getByLabel("Selectivity")).toHaveValue("lowpass");
  await expect(build).toBeDisabled();
  await load(Buffer.from([1, 66, 67]));
  await expect(dialog.getByLabel("Selectivity")).toHaveValue("bandstop");
  await page.setViewportSize({ width: 390, height: 640 });
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await dialog.getByRole("button", { name: "Reset" }).click();
  await expect(dialog.getByLabel("Imported DTB")).toHaveCount(0);
  await expect(dialog.getByLabel("Selectivity")).toHaveValue("lowpass");
  expect(await calls(page, "created")).toEqual([]);
});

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

test("op-amp checks compare solved edges with the target and export a separate macro", async ({ page }) =>
{
  const dialog = await open(page);
  const check = dialog.getByRole("button", { name: "Check", exact: true });
  const download = dialog.getByRole("button", { name: /Download macro/ });
  await dialog.getByLabel("Realisation").selectOption("opamp");
  await dialog.getByLabel("Approximation").selectOption("inversechebyshev");
  await expect(download).toHaveCount(0);
  await check.click();
  await expect(download).toBeEnabled();
  await dialog.getByLabel("Op-amp model").selectOption("standard");
  await expect(download).toHaveCount(0);
  await check.click();
  await expect(dialog.getByText(/misses the requested limits/)).toContainText("1 dB at 10 kHz");
  const first = dialog.getByRole("row").nth(1);
  await expect(first).toContainText("-4.00 dB");
  await expect(first.getByRole("cell").nth(2).locator("small")).toHaveText("-3.00 dB");
  await expect(first).toContainText("-140.00°");
  await expect(first.getByRole("cell").nth(3).locator("small")).toHaveText("-135.00°");
  const active = { ...defaults, realisation: "active", approximation: "inversechebyshev" };
  const standard = { ...active, amplifier: { type: "standard" } };
  expect(await calls(page, "requests")).toEqual([{ ...active, amplifier: { type: "ideal" } }, standard]);
  const saving = page.waitForEvent("download");
  await download.click();
  const file = await saving;
  expect(file.suggestedFilename()).toBe("filter.tsm");
  expect(JSON.parse(await readFile(await file.path(), "utf8"))).toEqual({ terminals: ["IN", "OUT"] });
  expect(await calls(page, "exported")).toEqual([standard]);
  expect(await calls(page, "created")).toEqual([]);
  await dialog.getByRole("button", { name: "Build" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([standard]);
});

test("a custom op-amp keeps its source and explicit five-pin mapping through saved settings", async ({ page }) =>
{
  const dialog = await open(page);
  const check = dialog.getByRole("button", { name: "Check", exact: true });
  await dialog.getByLabel("Realisation").selectOption("opamp");
  await dialog.getByLabel("Op-amp model").selectOption("spice");
  const source = ".SUBCKT OP Y VCC N P VEE\nE1 Y 0 P N 1e5\n.ENDS OP\n";
  const input = dialog.getByLabel("SPICE model file");
  const editor = dialog.getByLabel("SPICE source");
  await input.setInputFiles({ name: "amp.lib", mimeType: "text/plain", buffer: Buffer.from(source) });
  await expect(editor).toHaveValue(source);
  await editor.fill("µ".repeat(32769));
  await expect(dialog.getByRole("alert")).toContainText("64 KiB");
  await expect(editor).toHaveValue(source);
  await dialog.getByLabel("Terminals").selectOption("5");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await input.setInputFiles({ name: "large.lib", mimeType: "text/plain", buffer: Buffer.alloc(65537, 65) });
  await expect(dialog.getByRole("alert")).toContainText("64 KiB");
  await expect(editor).toHaveValue(source);
  await dialog.getByLabel("Subcircuit name").fill("OP");
  await dialog.getByLabel("Non-inverting (+)").fill("P");
  await dialog.getByLabel("Inverting (−)").fill("N");
  await dialog.getByLabel("Output", { exact: true }).fill("Y");
  await dialog.getByLabel("Positive rail").fill("VCC");
  await dialog.getByLabel("Negative rail").fill("vcc");
  await check.click();
  await expect(dialog.getByRole("alert")).toContainText("different .SUBCKT terminal");
  expect(await calls(page, "requests")).toEqual([]);
  await dialog.getByLabel("Negative rail").fill("VEE");
  await dialog.getByLabel("Supply (±V)").fill("12 V");
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save settings" }).click();
  const saved = await readFile(await (await saving).path());
  await dialog.getByRole("button", { name: "Reset" }).click();
  const incomplete = JSON.parse(saved.toString());
  delete incomplete.settings.amplifier.negativeRail;
  await dialog.getByLabel("Filter settings file").setInputFiles({
    name: "broken.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(incomplete)),
  });
  await expect(dialog.getByRole("alert")).toContainText("assign every terminal");
  await expect(dialog.getByLabel("Realisation")).toHaveValue("passive");
  await dialog.getByLabel("Filter settings file").setInputFiles({ name: "amp.json", mimeType: "application/json", buffer: saved });
  await expect(editor).toHaveValue(source);
  await check.click();
  await expect(dialog.getByRole("img")).toBeVisible();
  const amplifier = { type: "spice", model: "OP", source, positive: "P", negative: "N", output: "Y" };
  const spec = { ...defaults, realisation: "active" };
  expect(await calls(page, "requests")).toEqual([{ ...spec, amplifier: {
    ...amplifier, positiveRail: "VCC", negativeRail: "VEE", supply: 12,
  } }]);
  await dialog.getByRole("button", { name: "Edit model" }).click();
  await dialog.getByLabel("Terminals").selectOption("3");
  const three = source.replace("Y VCC N P VEE", "Y N P");
  await editor.fill(three);
  await page.setViewportSize({ width: 390, height: 640 });
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await check.click();
  await expect(dialog.getByRole("img")).toBeVisible();
  expect((await calls(page, "requests")).at(-1)).toEqual({ ...spec, amplifier: { ...amplifier, source: three } });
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
  await dialog.getByRole("button", { name: /Download macro/ }).click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot export this macro");
  await expect(dialog.getByRole("img")).toBeVisible();
  await dialog.getByRole("button", { name: "Build" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot open another draft");
  await expect(dialog.getByRole("img")).toBeVisible();
  await dialog.getByLabel("Source resistance").fill("100");
  await expect(dialog.getByRole("button", { name: "Build" })).toBeDisabled();
  await expect(dialog.getByRole("img")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
});
