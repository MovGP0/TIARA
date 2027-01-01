import { editorWindows, moveSelectedTab } from "./fixtures/editorWindows";
import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

const artwork = [
  "G04 Sensor board - top copper*", "%FSLAX24Y24*%", "%MOMM*%", "%ADD10C,0.40*%", "%ADD11C,2.00*%",
  "D10*", "X050000Y040000D02*", "X150000Y040000D01*", "X200000Y090000D01*", "X300000Y090000D01*",
  "X050000Y120000D02*", "X100000Y120000D01*", "X150000Y170000D01*", "X300000Y170000D01*",
  "D11*", "X050000Y040000D03*", "X300000Y090000D03*", "X050000Y120000D03*", "X300000Y170000D03*", "M02*", "",
].join("\r\n");
const drill = "; Plated holes\nM48\nMETRIC,TZ\nT01C0.800\n%\nT01\nX5.0Y4.0\nX30.0Y9.0\nX5.0Y12.0\nX30.0Y17.0\nM30\n";
const jobText = JSON.stringify({ FilesAttributes: [{ Path: "Top.gbr", FileFunction: "Copper,L1,Top" }] }, null, 2);
const openFile = (page: Page, name: string) => page.getByRole("button", { name: "Edit source " + name }).click();
const text = (page: Page, name = "Top.gbr") => page.getByRole("textbox", { name: "Source of " + name });
const calls = (page: Page): Promise<{ command: string; args: Record<string, unknown> }[]> =>
  page.evaluate(() => Reflect.get(window, "sourceCalls"));

async function start(page: Page) {
  await mockTauri(page, ({ empty, analysis, artwork, drill, jobText }) => {
    const sourceCalls: unknown[] = [];
    const originals = [artwork, drill];
    const revisions = [0, 0];
    const pads = [[5, 4], [30, 9], [5, 12], [30, 17]];
    function geometry(holes: boolean, extra = 0) {
      const flashes = pads.map(([x, y]) => ({ kind: "flash", polarity: "dark", position: { x, y },
        aperture: { kind: "circle", diameter: holes ? 0.8 : 2 } }));
      const strokes = [[5,4,15,4],[15,4,20,9],[20,9,30,9],[5,12,10,12],[10,12,15,17],[15,17,30,17]]
        .map(([x,y,a,b]) => ({ kind: "stroke", start: { x, y }, end: { x: a, y: b }, width: 0.4, polarity: "dark" }));
      return { bounds: { min: { x: 4, y: 3 }, max: { x: 31 + extra, y: 18 } },
        primitives: holes ? flashes : [...flashes, ...strokes] };
    }
    Object.assign(window, { isTauri: true, sourceCalls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { index: number; revision: number; text: string }) => {
        if (command.includes("gerber")) { sourceCalls.push({ command, args }); }
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_gerber_layers") {
          return { session: "files", jobText, layers: [
            { name: "Top.gbr", kind: "artwork", geometry: geometry(false) },
            { name: "Plated.drl", kind: "drill", geometry: geometry(true) },
          ] };
        }
        if (command === "read_gerber_source") { return { text: originals[args.index], revision: revisions[args.index] }; }
        if (command === "update_gerber_source") {
          if (args.revision !== revisions[args.index]) { throw new Error("Stale revision"); }
          if (args.text.includes("BAD")) { throw new Error("Unknown aperture D99"); }
          if (args.text.includes("SLOW")) {
            await new Promise(resolve => Reflect.set(window, "resumeParse", resolve));
          }
          revisions[args.index]++;
          originals[args.index] = args.text;
          const widened = args.text.includes("C,0.80");
          const drawing = geometry(args.index === 1, widened ? 0 : args.text.includes("SLOW") ? 50 : 10);
          if (widened) {
            for (const mark of drawing.primitives) { if ("width" in mark) { mark.width = 0.8; } }
          }
          return { geometry: drawing, revision: revisions[args.index] };
        }
        if (command === "save_gerber_source") { return "Copy.gbr"; }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, artwork, drill, jobText });
  await page.goto("/");
  await page.getByRole("button", { name: "Open Gerber", exact: true }).click();
  await openFile(page, "Top.gbr");
  await expect(text(page)).toHaveValue(artwork.replaceAll("\r", ""));
}

test("source tabs highlight Gerber, Excellon and job JSON beside the drawing", async ({ page }) => {
  await start(page);
  await expect(page.getByRole("img", { name: /^Gerber artwork/ })).toBeVisible();
  await expect(page.locator(".dock-divider")).toHaveCount(1);
  const ink = page.locator("pre[data-language=gerber]");
  await expect(ink.locator('[data-token=comment]')).toHaveText("G04 Sensor board - top copper*");
  await expect(ink.locator('[data-token=directive]').first()).toHaveText("%FS");
  if (process.env.TIARA_SOURCE_SCREENSHOT) { await page.screenshot({ path: process.env.TIARA_SOURCE_SCREENSHOT }); }
  await openFile(page, "Plated.drl");
  await expect(text(page, "Plated.drl")).toHaveValue(drill);
  await expect(page.locator("pre[data-language=excellon] [data-token=device]").first()).toHaveText("T01");
  await page.getByRole("button", { name: "Job JSON" }).click();
  await expect(text(page, "Job.gbrjob")).toHaveJSProperty("readOnly", true);
  await expect(page.locator("pre[data-language=json] [data-token=type]").first()).toHaveText('"FilesAttributes"');
  await openFile(page, "Top.gbr");
  await expect(text(page)).toBeVisible();
  await expect(page.locator(".dock-divider")).toHaveCount(1);
  expect((await calls(page)).filter(c => c.command === "read_gerber_source")).toHaveLength(2);
});

test("only current edits draw, invalid input retains artwork, save uses the accepted revision", async ({ page }) => {
  await start(page);
  const extent = page.locator('output[aria-label="Artwork extent"]');
  const original = await extent.textContent();
  await text(page).fill(artwork + "SLOW");
  await expect.poll(() => page.evaluate(() => Reflect.has(window, "resumeParse"))).toBe(true);
  await text(page).fill("BAD");
  await page.evaluate(() => Reflect.get(window, "resumeParse")());
  await expect(page.getByRole("alert")).toContainText("Unknown aperture D99");
  await expect(extent).toHaveText(original!);
  await expect(page.getByRole("button", { name: "Save As…", exact: true })).toBeDisabled();
  const next = artwork.replaceAll("X300000", "X400000");
  await text(page).fill(next);
  await expect(extent).toContainText("37");
  await text(page).press("Control+s");
  await expect(page.locator(".gerber-source")).toContainText("Saved as Copy.gbr");
  await expect(page.locator('[data-dock-tab="gerber-source-0"] .dirty-dot')).toHaveCount(0);
  const log = await calls(page);
  expect(log.filter(c => c.command === "update_gerber_source").at(-1)?.args).toEqual({ session: "files", index: 0, revision: 1, text: next });
  expect(log.find(c => c.command === "save_gerber_source")?.args).toEqual({ session: "files", index: 0, revision: 2 });
});

test("editing only trace width repaints at a fixed extent and tabs keep independent drafts", async ({ page }) => {
  await start(page);
  const image = () => page.locator("[data-gerber-stage] canvas").evaluate(canvas => (canvas as HTMLCanvasElement).toDataURL());
  const original = await image();
  const widened = artwork.replace("C,0.40", "C,0.80");
  await text(page).fill(widened);
  await expect.poll(async () => await image() !== original).toBe(true);
  await openFile(page, "Plated.drl");
  await text(page, "Plated.drl").fill(drill.replace("0.800", "1.200"));
  await expect(page.locator(".gerber-source:visible")).toContainText("Live preview");
  await expect(page.locator('[data-dock-tab^="gerber-source-"] .dirty-dot')).toHaveCount(2);
  await text(page, "Plated.drl").press("Control+w");
  await page.getByRole("dialog").getByRole("button", { name: "Discard", exact: true }).click();
  await expect(text(page)).toHaveValue(widened.replaceAll("\r", ""));
  expect((await calls(page)).filter(c => c.command === "update_gerber_source").map(c => c.args.index)).toEqual([0, 1, 1]);
});

test("unsaved layers block viewer close and app exit, discard restores original bytes", async ({ page }) => {
  await start(page);
  await text(page).fill("BAD");
  await expect(page.getByRole("alert")).toContainText("Unknown aperture");
  await page.getByRole("button", { name: "Close Gerber Viewer", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(text(page)).toHaveValue("BAD");
  await page.evaluate(() => Reflect.get(window, "__TAURI_INTERNALS__").invoke("plugin:event|emit",
    { event: "tiara:gerber-close-before-exit" }));
  await page.getByRole("dialog").getByRole("button", { name: "Discard", exact: true }).click();
  await expect(text(page)).toHaveCount(0);
  const log = await calls(page);
  expect(log.filter(c => c.command === "update_gerber_source").at(-1)?.args.text).toBe(artwork);
  expect(log.filter(c => c.command === "set_gerber_dirty").map(c => c.args.dirty)).toEqual([true, false]);
  expect(log.some(c => c.command === "close_gerber_layers")).toBe(false);
});

test("moving an unsaved source buffer preserves edits across windows", async ({page}) => {
  await start(page);
  const { children } = await editorWindows(page);
  const tab = page.getByRole("tab", { name: /Top.gbr/ });
  const draft = artwork.replaceAll("\r", "").replace("Sensor", "Draft");
  await text(page).fill(draft);
  await tab.press("Shift+F4");
  await expect.poll(() => children.length).toBe(1);
  const child = children[0];
  await expect(text(child)).toHaveValue(draft);
  const next = draft.replace("Draft", "Changed");
  await text(child).fill(next);
  await moveSelectedTab(child);
  await tab.click();
  await expect(text(page)).toHaveValue(next);
});

test("a viewer and its source share one editor window without losing the source draft", async ({page}) => {
  await start(page);
  const { children } = await editorWindows(page);
  const draft = artwork.replaceAll("\r", "").replace("Sensor", "Unsaved");
  await text(page).fill(draft);
  await page.getByRole("tab", { name: /Top.gbr/ }).press("Shift+F4");
  await expect.poll(() => children.length).toBe(1);
  const child = children[0];
  await expect(text(child)).toHaveValue(draft);
  await page.locator('[data-dock-tab="gerber"]').getByRole("tab").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to Editor 1" }).click();
  await expect(child.getByRole("img", { name: /^Gerber artwork/ })).toBeVisible();
  await child.getByRole("tab", { name: /Top.gbr/ }).click();
  await expect(text(child)).toHaveValue(draft);
  await child.getByRole("tab", { name: "Gerber Viewer" }).click();
  await expect(child.getByRole("img", { name: /^Gerber artwork/ })).toBeVisible();
  expect(children).toHaveLength(1);
});
