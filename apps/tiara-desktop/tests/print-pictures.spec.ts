import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Part, type SheetPicture, type Snapshot } from "../src/types";
import { draftSymbols } from "../src/draftSymbols";
import { mockTauri } from "./fixtures/tauri";

type Mode = "success" | "delayed" | "rejected" | "corrupt";
type Call = { command: string; args: Record<string, unknown> };

const owner = "picture-print:[]";
// A bordered picture between grid points: x 10.625, y 4.5 grid squares.
const picture: SheetPicture = { id: 7, x: 10.625, y: 4.5, width: 6.25, height: 3.5,
  inset: .25, borderWidth: .125, border: "#123456", background: "#ffffff", media: "gif" };

async function open(page: Page, mode: Mode, sheet?: Partial<Snapshot>)
{
  const snapshot: Snapshot = { ...emptySnapshot, documentId: "picture-print", interactiveOwner: owner, name: "Picture print",
    parts: [{ id: 1, kind: "R", value: "1k", label: "R1", at: { x: 4, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }],
    wires: [{ id: 2, kind: "Wire", from: { x: 2, y: 2 }, to: { x: 20, y: 2 } }],
    pictures: mode === "success" ? [{ ...picture, id: 9, x: 10 }, picture] : [picture], ...sheet } as Snapshot;
  await mockTauri(page, ({ snapshot, mode }) =>
  {
    const gif = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    let release = () => {};
    const held = new Promise<void>((resolve) => { release = resolve; });
    Object.assign(window, { isTauri: true, __printCalls: calls, __releasePicture: () => release(),
      print: () =>
      {
        calls.push({ command: "window.print", args: {} });
        setTimeout(() => window.dispatchEvent(new Event("afterprint")), 0);
      },
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "open_print_preview":
            calls.push({ command, args });
            return { session: "pictures", document: structuredClone(snapshot),
              page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } } };
          case "layout_print_preview":
            calls.push({ command, args });
            return { revision: `layout-${calls.length}`, left: 10, top: 10, scale: 0.6 };
          case "validate_print_preview":
          case "close_print_preview":
            calls.push({ command, args });
            return;
          case "schematic_picture_preview":
          {
            calls.push({ command, args });
            if (args.owner !== snapshot.interactiveOwner) { throw new Error("The schematic picture view changed."); }
            if (mode === "rejected") { throw new Error("The stored picture encoding is unavailable."); }
            if (mode === "delayed") { await held; }
            const bytes = mode === "corrupt" ? "not a picture" : atob(gif);
            return Uint8Array.from(bytes, (byte) => byte.charCodeAt(0)).buffer;
          }
          default: return structuredClone(snapshot);
        }
      } } });
  }, { snapshot, mode });
  await page.goto("/");
  await expect(page.getByRole("application", { name: "Schematic sheet" })).toBeVisible();
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { __printCalls: Call[] }).__printCalls);
}

async function commands(page: Page, command: string)
{
  return (await calls(page)).filter((call) => call.command === command);
}

async function file(page: Page, command: "mnPrintPreview" | "Print")
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator(`[data-command-id="${command}"]`).click();
  return page.getByRole("dialog", { name: "Print Preview" });
}

test("Print Preview draws decoded sheet pictures first and measures their fractional framed extent", async ({ page }) =>
{
  await open(page, "success", { virtualLabels: [
    { id: 21, end: { id: 2 }, label: "SENSE", offset: { x: 21, y: -1 }, at: { x: 23, y: 1 } },
  ] });
  const dialog = await file(page, "mnPrintPreview");
  const sheet = dialog.locator("[data-print-sheet]");
  await expect(sheet.getByText("SENSE")).toBeVisible();
  const printed = sheet.locator("[data-print-picture='7']");
  await expect(printed).toHaveAttribute("data-print-picture-state", "ready");
  await expect(printed).toHaveAttribute("transform", "translate(127.5 54)");
  await expect(printed.locator("image")).toHaveAttribute("href", /^data:image\/gif;base64,/);
  await expect(printed.locator("rect[stroke='#123456']")).toHaveAttribute("stroke-width", "1.5");
  await expect(printed.getByText("Picture unavailable")).toHaveCount(0);
  await expect(sheet.locator("[data-picture-id]")).toHaveCount(0);
  expect(await sheet.locator("[data-print-item]").evaluateAll((items) => items.map((item) => item.getAttribute("data-print-item"))))
    .toEqual(["9", "7", "2", "1"]);

  const print = dialog.getByRole("button", { name: "Print...", exact: true });
  await expect(print).toBeEnabled();
  const layouts = await commands(page, "layout_print_preview");
  const measured = layouts.at(-1)?.args.measured as { id: number; bounds: { left: number; top: number; right: number; bottom: number } }[];
  expect(measured.map(({ id }) => id).sort()).toEqual([1, 2, 7, 9]);
  expect(measured.find(({ id }) => id === 2)?.bounds.right).toBeGreaterThan(23 * 12);
  const bounds = measured.find(({ id }) => id === 7)?.bounds;
  // The frame spans (x, y) to (x + width, y + height) at 12 units per grid square.
  expect(bounds?.left).toBeCloseTo(10.625 * 12, 4);
  expect(bounds?.top).toBeCloseTo(4.5 * 12, 4);
  expect(bounds?.right).toBeCloseTo((10.625 + 6.25) * 12, 4);
  expect(bounds?.bottom).toBeCloseTo((4.5 + 3.5) * 12, 4);
  for (const request of await commands(page, "schematic_picture_preview"))
  {
    expect([7, 9]).toContain(request.args.id);
    expect(request.args).toEqual({ owner, id: request.args.id, pending: false });
  }

  await print.click();
  await expect.poll(async () => (await commands(page, "window.print")).length).toBe(1);
  expect((await commands(page, "validate_print_preview")).at(-1)?.args).toEqual({ session: "pictures", revision: expect.stringMatching(/^layout-/) });
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});

test("automatic Print waits for a delayed picture before layout and printing", async ({ page }) =>
{
  await open(page, "delayed");
  const dialog = await file(page, "Print");
  const printed = dialog.locator("[data-print-picture='7']");
  await expect(printed).toHaveAttribute("data-print-picture-state", "loading");
  await expect(dialog.getByText("Preparing page and font measurements…")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Print...", exact: true })).toBeDisabled();
  await page.waitForTimeout(300);
  expect(await commands(page, "layout_print_preview")).toEqual([]);
  expect(await commands(page, "window.print")).toEqual([]);

  await page.evaluate(() => (window as unknown as { __releasePicture: () => void }).__releasePicture());
  await expect.poll(async () => (await commands(page, "window.print")).length).toBe(1);
  await expect(dialog).toHaveCount(0);
  const order = (await calls(page)).map(({ command }) => command)
    .filter((command) => ["layout_print_preview", "validate_print_preview", "window.print"].includes(command));
  expect(order.slice(-3)).toEqual(["layout_print_preview", "validate_print_preview", "window.print"]);
  const measured = (await commands(page, "layout_print_preview")).at(-1)?.args.measured as { id: number }[];
  expect(measured.map(({ id }) => id).sort()).toEqual([1, 2, 7]);
});

for (const [mode, reason] of [["rejected", /encoding is unavailable/], ["corrupt", /could not be decoded/]] as const)
{
  test(`a ${mode} picture blocks layout and printing instead of printing its placeholder`, async ({ page }) =>
  {
    await open(page, mode);
    const dialog = await file(page, "Print");
    const printed = dialog.locator("[data-print-picture='7']");
    await expect(printed).toHaveAttribute("data-print-picture-state", "error");
    const alert = dialog.getByRole("alert");
    await expect(alert).toContainText("Picture 7 cannot be printed");
    await expect(alert).toContainText(reason);
    await expect(dialog.getByRole("button", { name: "Print...", exact: true })).toBeDisabled();
    await dialog.press("Control+p");
    await page.waitForTimeout(200);
    expect(await commands(page, "layout_print_preview")).toEqual([]);
    expect(await commands(page, "validate_print_preview")).toEqual([]);
    expect(await commands(page, "window.print")).toEqual([]);
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Close", exact: true }).click();
    await expect(dialog).toHaveCount(0);
  });
}

test("black schematic background keeps light controls, visible ink and white print paper", async ({ page }, info) =>
{
  const part = (id: number, kind: string, label: string, value: string, x: number, y: number, rotation: Part["rotation"] = "None"): Part =>
    ({ id, kind, label, value, at: { x, y }, rotation, hidden: false, locked: false, mirrored: false,
      pins: draftSymbols[kind].pins.map(({ name, x, y }) => ({ name, offset: { x, y } })) });
  await open(page, "success", {
    name: "Voltage divider", pictures: [],
    parts: [part(1, "V", "V1", "10", 11, 20), part(2, "R", "R1", "1k", 24, 9),
      part(3, "R", "R2", "1k", 36, 20, "Quarter"), part(4, "GND", "GND1", "", 36, 31),
      part(5, "Voltmeter", "VM1", "", 52, 20)],
    wires: [[11,17,11,9], [11,9,21,9], [27,9,36,9], [36,9,36,17], [36,23,36,31],
      [36,31,11,31], [11,31,11,23], [36,9,46,9], [46,9,46,19], [46,19,49,19],
      [36,31,46,31], [46,31,46,21], [46,21,49,21]].map(([x,y,u,v], index) =>
        ({ id: index + 6, kind: "Wire", from: { x, y }, to: { x: u, y: v } })),
  });
  const select = async (command: string) =>
  {
    await page.getByRole("menuitem", {name:"View",exact:true}).click();
    await page.locator('[data-command-id="view-appearance"]').click();
    await page.locator('[data-command-id="' + command + '"]').click();
  };
  await select("theme-light");
  await select("sheet-black");
  const canvas = page.locator(".canvas-area");
  await expect(canvas).toHaveCSS("background-color","rgb(0, 0, 0)");
  await expect(canvas.locator(".wire").first()).toHaveCSS("stroke", "rgb(70, 255, 223)");
  await expect(canvas.locator(".part").first()).toHaveCSS("stroke", "rgb(244, 246, 255)");
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme","light");
  await page.reload();
  await expect(canvas).toHaveCSS("background-color","rgb(0, 0, 0)");
  await page.screenshot({path: info.outputPath("black-sheet.png")});
  const preview = await file(page,"mnPrintPreview");
  await expect(preview.locator(".print-preview-paper svg")).toHaveCSS("background-color","rgb(255, 255, 255)");
  await expect(preview.locator("[data-print-sheet] [data-print-item] > line").first()).toHaveCSS("stroke","rgb(0, 0, 0)");
});
