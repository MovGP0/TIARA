import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";

const memo = "Divider output\nVout = \\f(10 V,2) = 5 V";
async function open(page: Page, installed = false)
{
  await mockTauri(page, ({ snapshot, installed }) =>
  {
    const captures: unknown[] = [];
    Object.assign(window, { captures, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (name: string, args: Uint8Array & { draft: { body: string }; source: string }) =>
      {
        const decoder = new TextDecoder();
        switch (name)
        {
          case "snapshot": return snapshot;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "equation_capabilities": return { mathcad: installed, nativeClipboard: true };
          case "help_equation_editor": captures.push("help"); return;
          case "open_equation_document": return "Replacement";
          case "prepare_result_text":
            if (args.draft.body === "bad") { throw new Error("Unbalanced fraction"); }
            return { lines: args.draft.body.split("\n").map(value => value.startsWith("Vout") ? [
              { type: "text", value: "Vout = " }, { type: "fraction", numerator: [{ type: "text", value: "10 V" }],
                denominator: [{ type: "text", value: "2" }] }, { type: "text", value: " = 5 V" },
            ] : [{ type: "text", value }]), fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7,
              exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1 };
          case "export_equation_drawing":
          {
            const tag = decoder.decode(args.slice(0, 3));
            if (tag === "svg") { captures.push({ tag, ...JSON.parse(decoder.decode(args.slice(3))) }); return null; }
            const frame = new DataView(args.buffer, args.byteOffset + 3);
            const width = frame.getUint32(0, true), height = frame.getUint32(4, true);
            const drawing = decoder.decode(args.slice(11 + width * height * 4));
            const pixels = args.slice(11, 11 + width * height * 4);
            captures.push({ tag, width, height, drawing, blank: pixels.every(n => n === 255) });
            if (tag === "jpg") { throw new Error("Choose a different file"); }
            return "tinaequ." + tag;
          }
          case "export_equation_mathcad": captures.push(args.source); return null;
          case "copy_equation_drawing":
          {
            const bytes = new DataView(args.buffer, args.byteOffset).getUint32(0, true);
            const data = JSON.parse(decoder.decode(args.slice(4, 4 + bytes)));
            const view = new DataView(args.buffer, args.byteOffset + 4 + bytes);
            const start = 12 + bytes + view.getUint32(0,true) * view.getUint32(4,true) * 4;
            captures.push({ ...data, drawing: decoder.decode(args.slice(start)) });
            if (captures.length > 1) { throw new Error("Clipboard is busy"); }
            return true;
          }
          default: return null;
        }
      },
    } });
  }, { snapshot: emptySnapshot, installed });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const editor = page.getByRole("dialog", { name: "Equation Editor" });
  const source = editor.getByRole("textbox", { name: "Equation source" });
  const button = (name: string) => editor.getByRole("button", { name, exact: true });
  const captures = () => page.evaluate(() => (window as unknown as { captures: Record<string, unknown>[] }).captures);
  async function menu()
  {
    await editor.getByRole("menuitem", { name: "File" }).click();
    await editor.getByRole("menuitem", { name: "Export", exact: true }).hover();
    await expect(editor.getByRole("menuitem", { name: "Bitmap…" })).toBeVisible();
  }
  async function choose(label: string)
  {
    await editor.getByRole("menuitem", { name: label }).click();
    await expect(editor).toHaveAttribute("aria-busy", "false");
  }
  return { editor, source, button, menu, choose, captures };
}

test("File Export renders every line, preserves Edit selection, and never saves the memo", async ({ page }) =>
{
  const { editor, source, button, menu, choose, captures } = await open(page);
  await source.fill(memo);
  await source.evaluate((pane: HTMLTextAreaElement) => pane.setSelectionRange(0, 7, "backward"));
  await expect(button("Help")).toBeEnabled();
  await menu();
  await expect(editor.getByText("MathCad…")).toHaveCount(0);
  await choose("Scalable Vector Graphics…");
  const [svg] = await captures();
  expect(svg.tag).toBe("svg");
  expect(svg.runs).toMatchObject(["Divider output", "Vout = ", "10 V", "2", " = 5 V"].map(text => ({ text })));
  expect(svg.bars).toHaveLength(1);
  await menu();
  await choose("Bitmap…");
  const bmp = (await captures())[1];
  expect(bmp).toMatchObject({ tag: "bmp", blank: false });
  expect(bmp.drawing).toContain("Divider output");
  expect(bmp.drawing).toContain("5 V");
  expect((bmp.width as number) - (svg.width as number)).toBeGreaterThan(0);
  expect(((bmp.width as number) - (svg.width as number)) * 3).toBe(((bmp.height as number) - (svg.height as number)) * 2);
  await menu();
  await choose("JPEG…");
  await expect(editor.getByRole("alert")).toContainText("Choose a different file");
  await expect(source).toHaveValue(memo);
  expect(await source.evaluate((pane: HTMLTextAreaElement) => [pane.selectionStart, pane.selectionEnd, pane.selectionDirection])).toEqual([0, 7, "backward"]);
  await button("New").click();
  await expect(page.getByRole("dialog", { name: "Discard equation changes?" })).toBeVisible();
});

test("View keeps the formatted drawing when exporting a metafile or copying a selection", async ({ page }) =>
{
  const { editor, source, button, menu, choose, captures } = await open(page);
  await source.fill(memo);
  await source.evaluate((pane: HTMLTextAreaElement) => pane.setSelectionRange(0, 7));
  await button("View").click();
  const preview = editor.getByRole("img", { name: "Formatted equation" });
  await expect(preview).toContainText("5 V");
  await button("Copy").click();
  await expect.poll(async () => (await captures()).length).toBe(1);
  const [copy] = await captures();
  expect(copy).toMatchObject({ text: "Divider", source: memo });
  expect(copy.drawing).toContain("5 V");
  await button("Copy").click();
  await expect(editor.getByRole("alert")).toContainText("Clipboard is busy");
  await menu();
  await choose("Windows Metafile…");
  expect((await captures())[2]).toMatchObject({ tag: "emf", blank: false });
  await expect(preview).toContainText("5 V");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/equation-drawing.png" });
  }
  await menu();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    const box = await editor.boundingBox();
    if (box) { await page.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/equation-export.png", clip: { ...box, height: 374 } }); }
  }
  await page.keyboard.press("Escape");
  await expect(editor).toBeVisible();
});

test("failed preparation never opens a picker, while an empty memo can export its blank margins", async ({ page }) =>
{
  const { source, editor, menu, choose, captures } = await open(page);
  await menu();
  await choose("Bitmap…");
  expect((await captures())[0]).toMatchObject({ tag: "bmp", blank: true });
  await source.fill("bad");
  await menu();
  await choose("JPEG…");
  await expect(editor.getByRole("alert")).toContainText("Unbalanced fraction");
  expect(await captures()).toHaveLength(1);
});

test("the Equation Editor opens TIARA help without optional software", async ({ page }) =>
{
  const { button, source, captures } = await open(page);
  await source.press("F1");
  await expect.poll(captures).toEqual(["help"]);
  await button("Help").click();
  await expect.poll(captures).toEqual(["help", "help"]);
});

test("the installed Mathcad tool receives the whole source independently of Help", async ({ page }) =>
{
  const { source, button, menu, choose, captures } = await open(page, true);
  await source.fill(memo);
  await button("Help").click();
  await menu();
  await choose("MathCad…");
  expect(await captures()).toEqual(["help", memo]);
  await button("View").click();
  await button("Open…").click();
  await page.getByRole("button", { name: "Discard and open" }).click();
  await expect(page.getByRole("img", { name: "Formatted equation" })).toContainText("Replacement");
});
