import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type SheetNote } from "../src/types";
import type { RunReport, ScriptFont } from "../src/python-shell/types";
import { mockTauri } from "./fixtures/tauri";

interface Args {
  owner?: string;
  session: string;
  id?: number;
  mode: string;
  action: string;
  text: string;
  font: ScriptFont;
  source: string;
  prompt: boolean;
  website?: string;
  pythonDockId?: string;
}

async function setup(page: Page, missing = false)
{
  await mockTauri(page, ({ empty, missing }) =>
  {
    const sheet = { ...empty, interactiveOwner: "owner", documentId: "draft" };
    const calls: { name: string; args: Args }[] = [];
    Object.defineProperty(navigator, "clipboard", { value: {
      writeText: async (value: string) => { Object.assign(window, { pyClipboard: value }); },
    } });
    let release: () => void;
    let script: { text: string; font: ScriptFont } | undefined;
    let id = 0;
    Object.assign(window, { isTauri: true, pyCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (name: string, args: Args) => {
        if (name.includes("python_shell") || name === "open_website" || name.startsWith("dock_")) { calls.push({ name, args }); }
        switch (name)
        {
          case "dock_snapshot": return structuredClone(sheet);
          case "dock_open": return;
          case "analysis_status": return { sources: [], result: null, canRepeat: false };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "open_python_shell":
            if (missing) { throw new Error("Python distribution not found!"); }
            return { version: "Python 3.15.3", path: "C:/Python/python.exe", session: String(++id), script: args.id ? script : null };
          case "python_shell_run":
          {
            if (args.mode !== "normal") { throw new Error("Configure TIARA_NODAL_SOLVER."); }
            const result: RunReport = { exitCode: 0, output: "", timedOut: false, cancelled: false, image: null };
            if (args.source === "wait") {
              await new Promise<void>(resolve => { release = resolve; });
              result.cancelled = true;
            }
            else if (args.source === "timeout") { result.timedOut = true; }
            else if (args.source === "image") {
              result.image = Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="), c => c.charCodeAt(0));
            }
            else if (args.prompt) { result.output = "42\n"; }
            else { result.output = "Output voltage   2.50 V\nSeries current   2.50 mA\n"; }
            return result;
          }
          case "python_shell_stop": release(); return;
          case "python_shell_file":
            if (args.action === "new") { return { path: args.mode === "normal" ? "noname.py" : "noname.csv", text: "" }; }
            if (args.action === "open") { return { path: "Example.py", text: "print(2)" }; }
            if (args.action === "saveAs") { return null; }
            return { path: args.action === "terminal" ? "Terminal.txt" : "Divider.py", text: args.text };
          case "python_shell_place":
          {
            script = { text: args.text, font: args.font };
            const note: SheetNote = {
              id: 8, purpose: "PythonScript", kind: "Text", text: args.text, at: { x: 16, y: 12 },
              appearance: { background: 0xffffff, border: "solid", popup: false },
            };
            return Object.assign(sheet, { notes: [note], selected: [8], modified: true });
          }
          default: return structuredClone(sheet);
        }
      },
    } });
  }, { empty: emptySnapshot, missing });
  await page.goto("http://127.0.0.1:1422/");
}

async function open(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnPythonShell"]').click();
  return page.getByRole("tabpanel", { name: "Python Shell" });
}

function calls(page: Page, name: string)
{
  return page.evaluate(name => (window as unknown as { pyCalls: { name: string; args: Args }[] }).pyCalls
    .filter(call => call.name === name).map(call => call.args), name);
}

test("a missing interpreter leaves the shell closed", async ({ page }) => {
  await setup(page, true);
  const dialog = await open(page);
  await expect(page.getByRole("alert")).toContainText("Python distribution not found!");
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "python_shell_run")).toEqual([]);
});

test("Run uses the full editor and the protected prompt sends individual commands", async ({ page }) => {
  await setup(page);
  const dialog = await open(page);
  const editor = dialog.getByLabel("Python source");
  const terminal = dialog.getByLabel("Terminal", { exact: true });
  await expect(editor).toBeFocused();
  await expect(terminal).toHaveValue(">>>  ");
  await dialog.getByText("Voltage divider example").click();
  await expect(dialog.locator('pre [data-token="type"]').first()).toHaveText("print");
  expect(await calls(page, "python_shell_run")).toEqual([]);
  await editor.press("F5");
  await expect(terminal).toHaveValue("Output voltage   2.50 V\nSeries current   2.50 mA\n>>>  ");
  await terminal.press("Control+End");
  await terminal.press("Backspace");
  await expect(terminal).toHaveValue(/>>>  $/);
  await terminal.pressSequentially("6 * 7");
  await terminal.press("Enter");
  await expect(terminal).toHaveValue(/>>>  6 \* 7\n42\n>>>  $/);
  expect(await calls(page, "python_shell_run")).toEqual([
    { session: "1", mode: "normal", source: await editor.inputValue(), prompt: false },
    { session: "1", mode: "normal", source: "6 * 7", prompt: true },
  ]);
  await dialog.getByText("Select all").click();
  expect(await terminal.evaluate((t: HTMLTextAreaElement) => t.selectionEnd - t.selectionStart)).toBe((await terminal.inputValue()).length);
  await dialog.getByText("Copy all").click();
  expect(await page.evaluate(() => (window as unknown as { pyClipboard: string }).pyClipboard)).toBe(await terminal.inputValue());
  await dialog.getByText("Save output…").click();
  expect((await calls(page, "python_shell_file")).at(-1)?.text).toBe(await terminal.inputValue());
  await expect(dialog.getByText("noname.py", { exact: false })).toBeVisible();
  await dialog.getByText("Clear").click();
  await expect(terminal).toHaveValue(">>>  ");
  await editor.press("F1");
  await expect.poll(() => calls(page, "open_website")).toEqual([{ website: "pythonShell" }]);
});

test("placement and double click keep the script inert until explicit execution", async ({ page }) => {
  await setup(page);
  const dialog = await open(page);
  const editor = dialog.getByLabel("Python source");
  await editor.fill("if True:");
  await editor.press("Enter");
  await expect(editor).toHaveValue("if True:\n    ");
  await editor.fill("if True:\n\n");
  await editor.press("Tab");
  await editor.pressSequentially("print(1)");
  await dialog.getByText("Hide marker").click();
  await expect(editor).toHaveValue("if True:\n\n# Hide from here\n    print(1)");
  await dialog.getByText("Settings", { exact: true }).click();
  await dialog.getByLabel("Editor size").selectOption("14");
  await dialog.getByRole("button", { name: "Italic" }).click();
  await dialog.getByText("Apply").click();
  await dialog.getByText("Place on schematic").click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => calls(page, "close_python_shell")).toEqual([{ session: "1" }]);
  await expect(page.getByLabel("Script on schematic").locator('[data-token="keyword"]').first()).toHaveText("if");
  await expect(page.locator('[data-note-id="8"] text')).toHaveCSS("fill", "rgb(0, 0, 0)");
  const frame = page.locator('[data-note-id="8"] [data-native-text-frame]');
  await expect(frame).toBeInViewport();
  expect((await frame.boundingBox())!.width).toBeGreaterThan(100);
  expect(await page.locator('[data-note-id="8"] tspan').nth(1).textContent()).toBe(" ");
  await page.locator('[data-note-id="8"] tspan').first().dblclick();
  await expect(editor).toHaveValue("if True:\n\n# Hide from here\n    print(1)");
  await editor.press("Control+,");
  await expect(dialog.getByLabel("Editor size")).toHaveValue("14");
  await expect(dialog.getByRole("button", { name: "Italic" })).toHaveAttribute("aria-pressed", "true");
  await dialog.getByText("Cancel").click();
  await editor.fill("print(3)");
  await dialog.getByText("Update schematic").click();
  expect(await calls(page, "open_python_shell")).toEqual([{ owner: "owner" }, { owner: "owner", id: 8 }]);
  expect((await calls(page, "python_shell_place")).at(-1)).toMatchObject({ text: "print(3)", session: "2" });
  expect(await calls(page, "python_shell_run")).toEqual([]);
  await expect(page.locator('[data-note-id="8"] tspan')).toHaveText("print(3)");
});

test("closing and changing modes protect edits, file cancellation preserves the current document", async ({ page }) => {
  await setup(page);
  const dialog = await open(page);
  const editor = dialog.getByLabel("Python source");
  await editor.press("Control+o");
  await expect(editor).toHaveValue("print(2)");
  await editor.fill("print(3)");
  await editor.press("Control+Shift+s");
  await expect(dialog.locator(".py-filename")).toHaveText("Example.py · Modified");
  await page.evaluate(() => (window as unknown as {
    __TAURI_INTERNALS__: { invoke: (key: string, value: { event: string }) => Promise<void> };
  }).__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tiara:python-close-before-exit" }));
  const confirm = page.getByRole("dialog", { name: "Discard unsaved changes?" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await expect(editor).toHaveValue("print(3)");
  await editor.press("Control+s");
  await expect(dialog.locator(".py-filename")).toHaveText("Divider.py");
  await editor.fill("print(4)");
  await dialog.getByLabel("Mode").selectOption("nodalSolver");
  await confirm.getByRole("button", { name: "Discard changes" }).click();
  const csv = dialog.getByLabel("CSV input");
  await expect(csv).toHaveValue("");
  await csv.fill("R1,1,1000,1,0");
  await csv.press("F5");
  await expect(dialog.getByRole("alert")).toContainText("TIARA_NODAL_SOLVER");
  await csv.press("Control+w");
  await confirm.getByRole("button", { name: "Discard changes" }).click();
  await expect(dialog).toHaveCount(0);
  await open(page);
  await expect(editor).toHaveValue("");
  await expect(dialog.getByLabel("Mode")).toHaveValue("normal");
});

test("the script tab keeps the draft, output and panel size while the schematic is active", async ({ page }) => {
  await setup(page);
  const pane = await open(page);
  const editor = pane.getByLabel("Python source");
  const terminal = pane.getByLabel("Terminal", { exact: true });
  const tab = page.getByRole("tab", { name: /noname.py/ });
  const sheet = page.getByRole("tablist", { name: "Open circuits" }).getByRole("tab").first();
  await expect(tab).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(pane.getByLabel("Editor font")).toHaveCount(0);
  expect((await editor.boundingBox())!.width).toBeGreaterThan(0.9 * page.viewportSize()!.width);
  await pane.getByText("Voltage divider example").click();
  await editor.press("F5");
  await expect(terminal).toHaveValue(/2.50 V/);
  const splitter = pane.getByRole("separator", { name: "Resize terminal" });
  const before = (await terminal.boundingBox())!.height;
  await splitter.press("ArrowUp");
  expect((await terminal.boundingBox())!.height).toBeGreaterThan(before);
  await sheet.click();
  await expect(pane).toBeHidden();
  await expect(sheet).toHaveAttribute("aria-selected", "true");
  await tab.click();
  await expect(editor).toHaveValue(/Voltage divider/);
  await expect(terminal).toHaveValue(/2.50 V/);
  await expect(splitter).toHaveAttribute("aria-valuenow", "35");
  const handle = (await splitter.boundingBox())!;
  await page.mouse.move(handle.x + 100, handle.y + 3);
  await page.mouse.down();
  await page.mouse.move(handle.x + 100, handle.y - 42);
  await page.mouse.up();
  expect(Number(await splitter.getAttribute("aria-valuenow"))).toBeGreaterThan(35);
  const height = (await editor.boundingBox())!.height;
  await pane.getByLabel("Collapse terminal").click();
  await expect(terminal).toBeHidden();
  expect((await editor.boundingBox())!.height).toBeGreaterThan(height);
  await editor.press("F5");
  await expect(terminal).toBeVisible();
  await sheet.click();
  await page.getByLabel("Close Python Shell").click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(editor).toHaveValue(/Voltage divider/);
  expect(await calls(page, "open_python_shell")).toHaveLength(1);
});

test("settings apply to new scripts and cancelled changes have no effect", async ({ page }) => {
  await setup(page);
  const pane = await open(page);
  const editor = pane.getByLabel("Python source");
  await editor.press("Control+,");
  await pane.getByLabel("Editor size").selectOption("20");
  await pane.getByText("Apply").click();
  await page.getByLabel("Close Python Shell").click();
  await open(page);
  await expect(editor).toHaveCSS("font-size", "20px");
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.getByRole("menuitem", { name: /Editor settings/ }).click();
  await pane.getByLabel("Editor size").selectOption("11");
  await pane.getByText("Cancel").click();
  await expect(editor).toHaveCSS("font-size", "20px");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: /Open…/ }).click();
  await expect(editor).toHaveValue("print(2)");
});

test("splitting the Python tab keeps a live circuit, script draft and resized terminal", async ({ page }) => {
  await setup(page);
  const shell = await open(page);
  const source = shell.getByLabel("Python source");
  await source.fill("print('split')");
  await source.press("F5");
  const terminal = shell.getByLabel("Terminal", { exact: true });
  await expect(terminal).toHaveValue(/2.50 V/);
  await shell.getByLabel("Resize terminal").press("ArrowUp");
  const tab = page.getByRole("tab", { name: /noname.py/ });
  await tab.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Split right" }).click();
  await expect(page.getByRole("tablist", { name: "Split editors" })).toBeVisible();
  await expect.poll(() => calls(page, "dock_snapshot")).toHaveLength(1);
  await expect(page.locator(".circuit-pane .canvas-area")).toBeVisible();
  const divider = page.getByRole("separator", { name: "Resize editor groups" });
  await divider.press("ArrowRight");
  await expect(divider).toHaveAttribute("aria-valuenow", "55");
  await expect(source).toHaveValue("print('split')");
  await tab.press("Shift+F10");
  await page.getByRole("menuitem", { name: "Unsplit all" }).click();
  await expect(divider).toHaveCount(0);
  await expect(terminal).toHaveValue(/2.50 V/);
  await expect(shell.getByLabel("Resize terminal")).toHaveAttribute("aria-valuenow", "35");
  await expect(source).toHaveValue("print('split')");
  expect(await calls(page, "open_python_shell")).toHaveLength(1);
});

test("a second webview edits the original Python session and docks with its last keystroke", async ({ page, context }) => {
  await setup(page);
  const shell = await open(page);
  const source = shell.getByLabel("Python source");
  await source.fill("print('before')");
  await source.press("F5");
  await expect(shell.getByLabel("Terminal", { exact: true })).toHaveValue(/2.50 V/);
  const tab = page.getByRole("tab", { name: /noname.py/ });
  await tab.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to new window" }).click();
  await expect(tab).toHaveCount(0);
  await expect(page.getByRole("tablist", { name: "Open circuits" }).getByRole("tab")).toHaveAttribute("aria-selected", "true");
  await expect.poll(() => calls(page, "dock_open")).toHaveLength(1);
  const [{ pythonDockId }] = await calls(page, "dock_open");
  expect(pythonDockId).toMatch(/^[a-f0-9]{32}$/);

  // Only native window creation and destruction are mocked. These pages use
  // separate React roots and communicate over the production channel.
  const child = await context.newPage();
  await child.exposeFunction("returnEditor", () => page.evaluate(() =>
    Reflect.get(window, "__TAURI_INTERNALS__").invoke("plugin:event|emit", { event: "tiara:dock-return", payload: "python" })));
  await mockTauri(child, () => {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: "dock-python" } },
      invoke: async (name: string, args: { id: string }) => {
        if (name === "dock_done" && args.id === "python") { return Reflect.get(window, "returnEditor")(); }
        throw new Error("Unexpected detached command " + name);
      },
    } });
  });
  await child.goto(page.url() + "?detached=python&pythonDockId=" + pythonDockId);
  const floating = child.getByLabel("Python source");
  const output = child.getByLabel("Terminal", { exact: true });
  await expect(floating).toHaveValue("print('before')");
  await expect(output).toHaveValue(/2.50 V/);
  await floating.fill("wait");
  await floating.press("F5");
  await child.getByRole("button", { name: "Stop" }).click();
  await expect(output).toHaveValue("Cancelled\n>>>  ");
  await floating.press("Control+s");
  await expect(child.locator(".py-filename")).toHaveText("Divider.py");
  await child.getByLabel("Collapse terminal").click();
  await expect(output).toBeHidden();
  await floating.fill("");
  await floating.pressSequentially("print(42)");
  await child.getByRole("button", { name: "Dock in main window" }).click();
  await expect(source).toHaveValue("print(42)");
  await child.close();
  await expect(page.getByRole("tab", { name: /Divider.py/ })).toHaveAttribute("aria-selected", "true");
  await shell.getByLabel("Expand terminal").click();
  await expect(shell.getByLabel("Terminal", { exact: true })).toHaveValue("Cancelled\n>>>  ");
  expect(await calls(page, "open_python_shell")).toHaveLength(1);
  expect(await calls(page, "close_python_shell")).toHaveLength(0);
  expect((await calls(page, "python_shell_run")).at(-1)).toMatchObject({ session: "1", source: "wait" });
});

test("Stop, timeout and image replacement leave the terminal ready on a narrow screen", async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 660 });
  await setup(page);
  const dialog = await open(page);
  const editor = dialog.getByLabel("Python source");
  const terminal = dialog.getByLabel("Terminal", { exact: true });
  await editor.fill("wait");
  await editor.press("F5");
  await dialog.getByRole("button", { name: "Stop" }).click();
  await expect(terminal).toHaveValue("Cancelled\n>>>  ");
  await editor.fill("image");
  await editor.press("F5");
  await expect(dialog.getByRole("img")).toBeVisible();
  await dialog.getByRole("img").click();
  const viewer = page.getByRole("dialog", { name: "PyImage.png" });
  await expect(viewer).toBeVisible();
  await viewer.press("Escape");
  await expect(viewer).toHaveCount(0);
  await editor.fill("timeout");
  await editor.press("F5");
  await expect(dialog.getByRole("img")).toHaveCount(0);
  await expect(terminal).toHaveValue("Timeout received\n>>>  ");
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
