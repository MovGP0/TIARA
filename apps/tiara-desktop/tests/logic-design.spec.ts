import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { LogicAnalysis, LogicInput } from "../src/logic-design/types";
import { mockTauri } from "./fixtures/tauri";

interface State
{
  websites: string[];
  requests: LogicInput[];
  created: LogicInput[];
  release: () => void;
}

const majority = "AB + AC + BC";

async function open(page: Page, fail = false)
{
  await mockTauri(page, ({ empty, majority, fail }) =>
  {
    const documents = [{ id: "original", name: "Original", modified: true }];
    const state: State = { websites: [], requests: [], created: [], release: () => {} };
    const sheet = { ...empty, documents, name: "Original", documentId: "original", modified: true };
    Object.assign(window, { isTauri: true, logic: state, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: LogicInput & { website: string }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_website") { state.websites.push(args.website); return; }
        if (command === "create_logic_schematic")
        {
          state.created.push(args);
          if (fail) { throw new Error("Cannot open another draft."); }
          documents.push({ id: "generated", name: "Logic", modified: true });
          return { ...sheet, documentId: "generated", name: "Logic" };
        }
        if (command !== "analyze_logic_design") { return structuredClone(sheet); }
        state.requests.push(args);
        const { variables, expression } = args;
        if (expression === "A+") { throw new Error("Expected an operand after +."); }
        if (expression === "A") { await new Promise<void>(resolve => { state.release = resolve; }); }
        const rows = Array.from({ length: 2 ** variables }, (_, i) => i);
        if (expression === "A^B^C^D^E^F^G^H")
        {
          const high = rows.filter(i => i.toString(2).replaceAll("0", "").length % 2);
          const cubes = high.map(i => i.toString(2).padStart(variables, "0"));
          const simplified = cubes.map(cube => [...cube].map((bit, i) => "ABCDEFGH"[i] + (bit === "0" ? "'" : "")).join("")).join(" + ");
          return { variables, minterms: high, maxterms: rows.filter(i => !high.includes(i)), exact: true,
            simplified, cover: cubes, primes: cubes } satisfies LogicAnalysis;
        }
        const fixtures: Record<string, [number[], string[]]> = {
          [majority]: [[3, 5, 6, 7], ["11-", "1-1", "-11"]],
          A: [rows.slice(rows.length / 2), ["1".padEnd(variables, "-")]],
          "A'": [rows.slice(0, rows.length / 2), ["0".padEnd(variables, "-")]],
          AB: [rows.slice(rows.length * 3 / 4), ["11".padEnd(variables, "-")]],
          "0": [[], []], "1": [rows, ["-".repeat(variables)]],
        };
        const [high, cubes] = fixtures[expression];
        return { variables, minterms: high, maxterms: rows.filter(i => !high.includes(i)), exact: variables < 8,
          simplified: expression, cover: cubes, primes: cubes } satisfies LogicAnalysis;
      },
    } });
  }, { empty: emptySnapshot, majority, fail });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  const item = page.locator('[data-command-id="LogicConverter1"]');
  await expect(item).toContainText("Shift+Ctrl+L");
  await item.click();
  const dialog = page.getByRole("dialog", { name: "Logic Design" });
  await expect(dialog.getByRole("textbox")).toBeFocused();
  return dialog;
}

function calls(page: Page, key: "created" | "requests" | "websites")
{
  return page.evaluate(key => (window as unknown as { logic: State }).logic[key], key);
}

test("majority function, Gray map, prime products and explicit creation in a separate tab", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByText("Try a three-input majority gate").click();
  const table = dialog.getByRole("table", { name: "Truth table" });
  await expect(table.getByRole("row")).toHaveCount(9);
  await expect(table.getByRole("row").nth(6).getByRole("cell")).toHaveText(["1", "0", "1", "1"]);
  await dialog.getByText("Minterm / Maxterm", { exact: true }).click();
  await expect(dialog.getByText("Σm(3, 5, 6, 7)")).toBeVisible();
  await expect(dialog.getByText("ΠM(0, 1, 2, 4)")).toBeVisible();
  await expect(dialog.getByText("A'BC + AB'C + ABC' + ABC")).toBeVisible();
  await expect(dialog.getByText("(A+B+C) * (A+B+C') * (A+B'+C) * (A'+B+C)")).toBeVisible();
  await dialog.getByText("Karnaugh map", { exact: true }).click();
  const map = dialog.getByRole("table");
  await expect(map.getByRole("columnheader")).toHaveText(["A ＼ BC", "00", "01", "11", "10"]);
  await dialog.getByRole("button", { name: "AB", exact: true }).click();
  await expect(map.locator('[data-covered="true"]')).toHaveCount(2);
  for (const row of [6, 7])
  {
    await expect(map.getByRole("cell", { name: `Row ${row}, Fout 1` })).toHaveAttribute("data-covered", "true");
  }
  await dialog.getByText("Quine–McCluskey", { exact: true }).click();
  await expect(dialog.getByRole("row").nth(2).getByRole("cell")).toHaveText(["1-1", "AC", "5, 7", "Yes"]);
  await dialog.getByRole("button", { name: "Preview schematic" }).click();
  await expect(dialog.getByRole("img", { name: "Sum of products gate preview" })).toBeVisible();
  await expect(dialog.locator("svg rect")).toHaveCount(4);
  await expect(dialog.getByText("8u", { exact: true })).toBeVisible();
  await dialog.getByRole("textbox").press("Enter");
  expect(await calls(page, "created")).toEqual([]);
  await dialog.getByRole("button", { name: "Create new draft" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([{ expression: majority, variables: 3 }]);
  await expect(page.getByRole("tab", { name: /Logic/ })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("tab", { name: /Original/ }).click();
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
});

test("shortcut reopens the same function and New function resets the analysis", async ({ page }) =>
{
  const dialog = await open(page);
  await expect(dialog.getByRole("combobox")).toHaveValue("3");
  await page.keyboard.press("F1");
  await dialog.getByRole("button", { name: "Help" }).click();
  expect(await calls(page, "websites")).toEqual(["logicDesign", "logicDesign"]);
  await dialog.getByRole("combobox").selectOption("2");
  await dialog.getByRole("textbox").fill("AB");
  await dialog.getByRole("button", { name: "Karnaugh map" }).click();
  await expect(dialog.getByRole("table")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Control+Shift+l");
  await expect(dialog).toHaveCount(1);
  await expect(dialog.getByRole("textbox")).toHaveValue("AB");
  await expect(dialog.getByRole("combobox")).toHaveValue("2");
  await expect(dialog.getByRole("table", { name: /Karnaugh/ })).toBeVisible();
  await dialog.getByRole("button", { name: "New function" }).click();
  await expect(dialog.getByRole("textbox")).toHaveValue("");
  await expect(dialog.getByRole("combobox")).toHaveValue("3");
  await expect(dialog.getByRole("table")).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([]);
});

test("changing width enforces view limits and keeps the full 256-row truth table available", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByRole("textbox").fill("AB");
  await dialog.getByRole("button", { name: "Karnaugh map" }).click();
  await dialog.getByRole("combobox").selectOption("5");
  await expect(dialog.getByRole("button", { name: "Karnaugh map" })).toBeDisabled();
  await expect(dialog.getByRole("row")).toHaveCount(33);
  await dialog.getByRole("button", { name: "Schematic", exact: true }).click();
  await dialog.getByRole("combobox").selectOption("8");
  await expect(dialog.getByRole("button", { name: "Schematic", exact: true })).toBeDisabled();
  await expect(dialog.getByRole("row")).toHaveCount(257);
  await expect(dialog.getByText("The cover is equivalent. A smaller one may exist.")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Preview schematic" })).toBeDisabled();
  await page.setViewportSize({ width: 420, height: 640 });
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("a late result cannot replace a newer parse error or enable draft creation", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByRole("textbox").fill("A");
  await expect.poll(() => calls(page, "requests")).toEqual([{ variables: 3, expression: "A" }]);
  await dialog.getByRole("textbox").fill("A+");
  await expect(dialog.getByRole("alert")).toContainText("Expected an operand");
  await page.evaluate(() => (window as unknown as { logic: State }).logic.release());
  await expect(dialog.getByRole("button", { name: "Preview schematic" })).toBeDisabled();
  await expect(dialog.getByRole("table")).toHaveCount(0);
  await dialog.getByRole("textbox").fill("AB");
  await expect(dialog.getByRole("table")).toBeVisible();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  expect(await calls(page, "created")).toEqual([]);
});

test("a rejected draft leaves its preview open and keeps the current tab", async ({ page }) =>
{
  const dialog = await open(page, true);
  await dialog.getByRole("textbox").fill("AB");
  await dialog.getByRole("button", { name: "Preview schematic" }).click();
  await dialog.getByRole("button", { name: "Create new draft" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot open another draft");
  await expect(dialog.getByRole("img")).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
});

test("the gate preview distinguishes an inverter from either constant", async ({ page }) =>
{
  const dialog = await open(page);
  const preview = dialog.getByRole("img", { name: "Sum of products gate preview" });
  await dialog.getByRole("button", { name: "Schematic", exact: true }).click();
  await dialog.getByRole("textbox").fill("A'");
  await expect(preview.locator("circle")).toHaveCount(1);
  await expect(preview.locator("text")).toHaveText(["A", "1", "Fout"]);
  for (const bit of ["0", "1"])
  {
    await dialog.getByRole("textbox").fill(bit);
    await expect(preview.locator("text")).toHaveText([bit, "Fout"]);
    await expect(preview.locator("circle, rect")).toHaveCount(0);
  }
  expect(await calls(page, "created")).toEqual([]);
});

test("eight-input parity keeps 128 primes and 256 truth rows inside scrollable panels", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByRole("combobox").selectOption("8");
  await dialog.getByRole("textbox").fill("A^B^C^D^E^F^G^H");
  await expect(dialog.getByRole("row")).toHaveCount(257);
  await expect(dialog.getByText("High on 128 of 256 rows")).toBeVisible();
  await expect(dialog.locator(".logic-products button")).toHaveCount(128);
  const expansion = dialog.getByText("Fout · 128 products");
  await expansion.click();
  await expect(dialog.locator("details code")).toContainText("A'B'C'D'E'F'G'H");
  expect(await dialog.getByRole("region", { name: "Simplified function" }).evaluate(el => el.scrollHeight > el.clientHeight)).toBe(true);
  await expansion.click();
  for (const width of [1440, 720, 390])
  {
    await page.setViewportSize({ width, height: 768 });
    for (const view of ["Truth table", "Minterm / Maxterm", "Quine–McCluskey"])
    {
      await dialog.getByRole("button", { name: view }).click();
      expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
      for (const panel of [dialog.getByRole("region", { name: view }), dialog.getByRole("region", { name: "Simplified function" })])
      {
        expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth), `${width} px · ${view}`).toBe(true);
      }
      expect(await dialog.getByRole("region", { name: view }).evaluate(el => el.scrollHeight > el.clientHeight)).toBe(true);
    }
  }
  await expect(dialog.getByRole("row")).toHaveCount(129);
});
