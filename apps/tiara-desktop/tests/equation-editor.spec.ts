import { expect, test, type Page } from "@playwright/test";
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
      invoke: async (command: string, args?: { source?: string; draft?: { body: string } }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "prepare_result_text": return {
            lines: args!.draft!.body.split("\n").map(value => [{ type: "text", value }]),
            fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1,
            indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1,
          };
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
  const preview = editor.getByRole("region", { name: "Equation preview" });
  const lines = preview.locator("text[data-annotation-hit]");
  await saveAs.click();
  await expect(editor.getByRole("alert")).toContainText("could not be written");
  await expect(lines).toHaveText(text.split("\n"));
  await newDocument.click();
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Cancel", exact: true }).click();

  await preview.press("Control+Shift+s");
  await expect(editor.getByRole("status")).toHaveText("Saving equation…");
  await expect(save).toBeDisabled();
  await expect(newDocument).toBeDisabled();
  await page.evaluate(() => (window as unknown as { finishEquationSave: () => void }).finishEquationSave());
  await expect(editor.getByRole("status")).toHaveText("View mode");
  await expect(lines).toHaveText(text.split("\n"));
  await expect(editor.getByRole("alert")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { equationWrites: string[] }).equationWrites)).toEqual([text, text, text]);
  expect(await page.evaluate(() => (window as unknown as { schematicSaves: string[] }).schematicSaves)).toEqual([]);
  await newDocument.click();
  await expect(confirm).toHaveCount(0);
  await expect(source).toHaveValue("");
});

test("Anchor preserves selected text, advances the caret and previews only the caption across a TEQ round trip", async ({ page }) =>
{
  const prefix = "Ω 😀\nSee ";
  const token = "\\a(Link,http://www.)";
  const expected = prefix + token.repeat(2) + "here";
  await mockTauri(page, ({ snapshot, expected }) =>
  {
    let file: string | null = null;
    const calls: string[] = [];
    Object.assign(window, { equationCalls: calls, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args?: { source?: string; draft?: { body: string; format: string } }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "save_equation_document": calls.push(command); file = args!.source!; return true;
          case "open_equation_document": calls.push(command); return file;
          case "prepare_result_text": {
            calls.push(command);
            if (args?.draft?.format !== "Tina" || args.draft.body !== expected)
            { throw new Error("Formatted text, line 1: Invalid markup"); }
            const anchor = { type: "anchor", caption: [{ type: "text", value: "Link" }], destination: "http://www." };
            return {
              lines: [[{ type: "text", value: "Ω 😀" }], [{ type: "text", value: "See " }, anchor, anchor, { type: "text", value: "here" }]],
              fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1,
              indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1,
            };
          }
          default: return null;
        }
      },
    } });
  }, { snapshot: emptySnapshot, expected });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const editor = page.getByRole("dialog", { name: "Equation Editor" });
  const source = editor.getByRole("textbox", { name: "Equation source" });
  const button = (name: string) => editor.getByRole("button", { name, exact: true });
  const calls = () => page.evaluate(() => (window as unknown as { equationCalls: string[] }).equationCalls);
  await source.fill(prefix + "here");
  await source.evaluate((pane: HTMLTextAreaElement, offset) => pane.setSelectionRange(offset, offset + 4, "backward"), prefix.length);
  await button("Anchor").click();
  await expect(source).toHaveValue(prefix + token + "here");
  await expect(source).toBeFocused();
  expect(await source.evaluate((pane: HTMLTextAreaElement) => [pane.selectionStart, pane.selectionEnd]))
    .toEqual([prefix.length + 20, prefix.length + 20]);
  await button("Anchor").press("Enter");
  await expect(source).toHaveValue(expected);
  expect(await calls()).toEqual([]);
  const preview = editor.getByRole("region", { name: "Equation preview" });
  for (const reopen of [false, true])
  {
    await button("View").click();
    await expect(button("Anchor")).toHaveCount(0);
    await expect(preview).toBeFocused();
    const captions = preview.locator("text[data-annotation-hit]").filter({ hasText: "Link" });
    await expect(captions).toHaveCount(2);
    await expect(captions.first()).toHaveCSS("text-decoration-line", "underline");
    await expect(preview).not.toContainText("http");
    await expect(preview.getByRole("link")).toHaveCount(0);
    if (reopen) { break; }
    await preview.press("Control+s");
    await expect(button("New")).toBeEnabled();
    await preview.press("Control+n");
    await expect(source).toHaveValue("");
    await source.press("Control+o");
    await expect(source).toHaveValue(expected);
  }
  expect(await calls()).toEqual(["prepare_result_text", "save_equation_document", "open_equation_document", "prepare_result_text"]);
  await button("Edit").click();
  await expect(source).toHaveValue(expected);
  await source.fill("\\a(bad");
  await button("View").click();
  await expect(editor.getByRole("alert")).toContainText("Invalid markup");
  await expect(source).toHaveValue("\\a(bad");
  await source.fill("");
  for (const tool of ["Fraction", "Exponent", "Index", "Special character", "Symbol"])
  { await button(tool).click(); }
  await expect(source).toHaveValue("\\f(n,d)\\e(x,2)\\i(a,i)\\o(U,^)\\s(b)");
  await source.fill("Ω".repeat(32759));
  await button("Anchor").click();
  await expect(editor.getByRole("alert")).toContainText("65,536 UTF-8 bytes");
  expect(await source.inputValue()).toBe("Ω".repeat(32759));
});

interface EquationClipboard
{
  value: string;
  writes: number;
  deny?: boolean;
  image?: { type: string; width: number; height: number };
}

async function equationTools(page: Page)
{
  await mockTauri(page, (snapshot) =>
  {
    const clipboard: EquationClipboard = { value: "Initial\r\ntext", writes: 0 };
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      writeText: async (text: string) =>
      {
        if (clipboard.deny) { throw new Error("Clipboard access denied"); }
        clipboard.value = text;
        clipboard.writes++;
      },
      readText: async () => clipboard.value,
      write: async ([item]: ClipboardItem[]) =>
      {
        const image = await item.getType("image/png");
        const bitmap = await createImageBitmap(image);
        clipboard.image = { type: image.type, width: bitmap.width, height: bitmap.height };
        bitmap.close();
        clipboard.value = await (await item.getType("text/plain")).text();
        clipboard.writes++;
      },
    } });
    Object.assign(window, { equationClipboard: clipboard, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args?: { draft?: { body: string } }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "prepare_result_text": return {
            lines: args!.draft!.body.split("\n").map(value => value === "\\e(V,2)"
              ? [{ type: "exponent", base: [{ type: "text", value: "V" }], exponent: [{ type: "text", value: "2" }] }]
              : [{ type: "text", value }]),
            fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1,
            indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1,
          };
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
  const button = (name: string) => editor.getByRole("button", { name, exact: true });
  const clipboard = () => page.evaluate(() => (window as unknown as { equationClipboard: EquationClipboard }).equationClipboard);
  const select = (start: number, end = start) => source.evaluate((pane: HTMLTextAreaElement, range) =>
    pane.setSelectionRange(range.start, range.end, "backward"), { start, end });
  return { editor, source, button, clipboard, select };
}

test("standalone clipboard operations use the equation selection, preserve undo and never cut on denied access", async ({ page }) =>
{
  const { editor, source, button, clipboard, select } = await equationTools(page);
  await source.fill("αΩ🙂");
  await select(1);
  await button("Cut").click();
  expect((await clipboard()).writes).toBe(0);
  await button("Paste").click();
  await expect(source).toHaveValue("αInitial\ntextΩ🙂");
  await source.press("Control+z");
  await expect(source).toHaveValue("αΩ🙂");
  await button("Copy").click();
  expect((await clipboard()).value).toBe("αΩ🙂");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => [pane.selectionStart, pane.selectionEnd])).toEqual([0, 4]);
  await select(2, 4);
  await button("Cut").click();
  await expect(source).toHaveValue("αΩ");
  expect((await clipboard()).value).toBe("🙂");
  await source.press("Control+z");
  await expect(source).toHaveValue("αΩ🙂");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => [pane.selectionStart, pane.selectionEnd, pane.selectionDirection]))
    .toEqual([2, 4, "backward"]);
  await source.press("Control+y");
  await expect(source).toHaveValue("αΩ");
  await source.press("Control+a");
  await button("Paste").click();
  await expect(source).toHaveValue("🙂");
  await page.evaluate(() => { (window as unknown as { equationClipboard: EquationClipboard }).equationClipboard.deny = true; });
  await button("Select all").click();
  await button("Cut").click();
  await expect(editor.getByRole("alert")).toContainText("Clipboard access denied");
  await expect(source).toHaveValue("🙂");
});

test("Equation Settings stage font and spacing and View copies the whole drawing with selected source", async ({ page }) =>
{
  const { editor, source, button, clipboard, select } = await equationTools(page);
  const settings = page.getByRole("dialog", { name: "Settings", exact: true });
  const font = page.getByRole("dialog", { name: "Font", exact: true });
  const ratio = settings.getByRole("spinbutton", { name: "Exponent relative size" });
  const expression = "\\e(V,2)\nΩ";
  await source.fill(expression);
  await select(3, 4);
  await button("View").click();
  const drawing = editor.getByRole("img", { name: "Formatted equation" });
  const exponent = drawing.locator("text[data-annotation-hit]").filter({ hasText: "2" });
  await expect(exponent).toHaveCSS("font-size", "7.7px");
  await button("Settings…").click();
  await ratio.fill("90");
  await settings.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(exponent).toHaveCSS("font-size", "7.7px");
  await button("Settings…").click();
  await expect(ratio).toHaveValue("70");
  await ratio.fill("80");
  await settings.getByRole("button", { name: "Set…", exact: true }).click();
  await font.getByRole("textbox", { name: "Font family" }).or(font.getByRole("combobox", { name: "Font family" })).fill("Georgia");
  await font.getByRole("checkbox", { name: "Bold" }).check();
  await font.getByRole("button", { name: "OK", exact: true }).click();
  await settings.getByRole("button", { name: "OK", exact: true }).click();
  await expect(exponent).toHaveCSS("font-family", "Georgia");
  await expect(exponent).toHaveCSS("font-weight", "700");
  await expect(exponent).toHaveCSS("font-size", "8.8px");
  await expect(editor.getByRole("region", { name: "Equation preview" })).toHaveCSS("background-color", "rgb(255, 255, 255)");
  await expect(exponent).toHaveCSS("fill", "rgb(0, 0, 0)");
  await button("Copy").click();
  await expect.poll(async () => (await clipboard()).writes).toBe(1);
  const { value, image } = await clipboard();
  expect(value).toBe("V");
  expect(image?.type).toBe("image/png");
  expect(image!.height).toBeGreaterThan(2 * Number(await drawing.getAttribute("height")));
  await button("Edit").click();
  await expect(source).toHaveValue(expression);
  expect(await source.evaluate((pane: HTMLTextAreaElement) => [pane.selectionStart, pane.selectionEnd])).toEqual([3, 4]);
});
