import { expect, test, type Locator, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import type { HttpAction, HttpView, Row, SymbolPart } from "../src/parts/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// The native commands own the file picker, confirmation prompts and credentials.
// Simulate consent separately from clicking Connect so a premature read is observable.
async function openProfile(page: Page, plugin: "Database" | "HTTP")
{
  await mockTauri(page, ({ empty, analysis, plugin }) =>
  {
    const saved: Row = { id: 2_500_000, library: "Logic", name: "Buffer", kind: "symbol" };
    const items: Row[] = [];
    const calls: unknown[] = [];
    const reads: string[] = [];
    const database = plugin === "Database";
    const name = database ? "Lab inventory" : "Supplier catalogue";
    const source = database ? 0 : 1;
    const profile = { id: 2, kind: database ? "database" : "http", library: plugin, name } as const;
    const variant: Row = { id: 3, kind: "symbol", library: plugin, name: database ? "Buffers/B42" : "Line driver" };
    const fields = [{ name: "Manufacturer", value: "Sample Devices" }, { name: "MPN", value: "BUF-42" }];
    const display = { chooser: true, inherit: false, placed: false, show_name: false };
    const config = database ? {
      name, description: "Approved parts for the electronics lab", global_keys: false, timeout_seconds: 5,
      tables: [{ prefix: "Buffers", table: "Components", key: "StockCode", symbol: "SymbolRef",
        fields: [{ field: "Manufacturer", column: "Vendor", display },
          { field: "MPN", column: "OrderCode", display: { ...display, inherit: true } }],
        exclude_bom: "OmitFromBOM", exclude_board: "", exclude_sim: "" }],
    } : { name, description: "Parts available for prototyping", origin: "https://parts.example", categories_seconds: 600, parts_seconds: 60 };
    const pin = { electrical: "input", shape: "line", hidden: false, angle: 0, unit: 1, style: 1,
      length_nm: 2000000, number_size_nm: 700000, name_size_nm: 700000 };
    const symbol: SymbolPart = { name: saved.name, fields: [], simulation: null,
      body_styles: ["Default"], include_in_bom: true, on_board: true, exclude_from_sim: false,
      artwork: { show_names: true, show_numbers: true, name_offset_nm: 100000, graphics: [] },
      pins: [{ ...pin, name: "A", number: "1", position_nm: [-4000000, 0] },
        { ...pin, electrical: "output", name: "Y", number: "2", position_nm: [4000000, 0], angle: 180 }] };
    let session: HttpView | null = null;
    const consent = () => new Promise<boolean>(resolve => Reflect.set(window, "answerProfilePrompt", resolve));
    const bind = () => { items.push(variant); return variant.id; };
    Object.assign(window, { profileCalls: calls, profileReads: reads, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "symbol_libraries": return [{ name: saved.library, revision: saved.id, count: 1, edited: false }];
          case "find_library_parts": {
            const rows = args.symbolsOnly ? [saved] : [...items, saved];
            const found = rows.filter(row => !args.footprintsOnly && (!args.library || row.library === args.library) &&
              [row.name, row.library, row === variant ? fields[1].value : ""].join(" ").toLowerCase().includes(String(args.query).toLowerCase()));
            return { rows: found, total: found.length };
          }
          case "add_part_library": {
            calls.push(args);
            if (args.source == null)
            {
              items.push({ id: 0, kind: "source", library: "sym-lib-table", name: "Database" },
                { id: 1, kind: "source", library: "sym-lib-table", name: "HTTP" });
              return 0;
            }
            if (args.source === source) { items.push(profile); return profile.id; }
            if (!database || args.source !== profile.id) { throw new Error("Wrong profile"); }
            if (!await consent()) { return null; }
            reads.push("Components");
            return bind();
          }
          case "library_part": {
            const row = args.id === saved.id ? saved : items[Number(args.id)];
            const data = row.kind === "source" ? [{ nickname: row.name, plugin: row.name, enabled: true, hidden: false,
              description: "KiCad library profile", options: "", uri: row.id ? "parts.kicad_httplib" : "lab.kicad_dbl" }, "symbol"]
              : row === variant ? { ...symbol, name: variant.name, fields, include_in_bom: false }
              : row === saved ? symbol : config;
            return { library: row.library, asset: { kind: row.kind, data }, footprint_id: null, links: [] };
          }
          case "http_library": {
            calls.push(args);
            const action = args.action as HttpAction;
            if (database || args.id !== profile.id) { throw new Error("Wrong HTTP profile"); }
            if (action.kind === "status") { return session; }
            if (action.kind === "disconnect") { session = null; return null; }
            if (action.kind === "connect")
            {
              if (!await consent()) { return null; }
              reads.push("categories");
              session = { category: null, parts: [], imported: null, categories: [
                { id: "p", name: "Passives", description: "", fields: [] },
                { id: "b", name: "Buffers", description: "Digital line drivers", fields: [] },
              ] };
              return session;
            }
            if (!session) { throw new Error("Consent required"); }
            if (action.kind === "category" && action.category === "b")
            {
              reads.push(action.category);
              session = { ...session, category: action.category, parts: [
                { id: "10", name: "Clock buffer", description: "Clock distribution", fields: [] },
                { id: "42", name: variant.name, description: "Single non-inverting buffer", fields },
              ] };
              return session;
            }
            if (action.kind === "import" && action.category === session.category && action.part === "42")
            {
              reads.push(action.part);
              return { ...session, imported: bind() };
            }
            throw new Error("Unexpected request");
          }
          case "place_library_part": Reflect.set(window, "placedProfilePart", args); break;
        }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, plugin });
  await page.goto("/");
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Component group").selectOption({ label: "Logic" });
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByRole("button", { name: "Import file…" }).click();
  await manager.getByRole("button", { name: new RegExp(plugin + ".*sym-lib-table") }).click();
  await manager.getByRole("button", { name: "Load library" }).click();
  await expect(manager.getByRole("combobox", { name: "Library", exact: true })).toHaveValue("");
  await expect(manager.getByRole("button", { name: "Place on draft" })).toBeDisabled();
  await expect(manager.getByRole("button", { name: "Edit library…" })).toBeDisabled();
  await expect(manager.getByRole("button", { name: "Export…" })).toBeDisabled();
  return manager;
}

const reads = (page: Page) => page.evaluate(() => Reflect.get(window, "profileReads"));
const calls = (page: Page) => page.evaluate(() => Reflect.get(window, "profileCalls"));

async function authorize(page: Page, connect: Locator)
{
  for (const allow of [false, true])
  {
    await connect.click();
    await page.waitForFunction(() => Reflect.has(window, "answerProfilePrompt"));
    await expect(connect).toBeDisabled();
    expect(await reads(page)).toEqual([]);
    await page.evaluate(answer =>
    {
      Reflect.get(window, "answerProfilePrompt")(answer);
      Reflect.deleteProperty(window, "answerProfilePrompt");
    }, allow);
    if (!allow) { await expect(connect).toBeEnabled(); expect(await reads(page)).toEqual([]); }
  }
}

async function placeVariant(page: Page, manager: Locator)
{
  await expect(manager.getByText("BUF-42", { exact: true })).toBeVisible();
  await expect(manager.getByText("Excluded from BOM · On board")).toBeVisible();
  await expect(manager.locator("[data-library-pin]")).toHaveCount(2);
  await manager.getByRole("button", { name: "Place on draft" }).click();
  await page.locator(".schematic").click({ position: { x: 140, y: 150 } });
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "placedProfilePart")))
    .toMatchObject({ id: 3, unit: 1, style: 1, functions: [] });
}

test("KiCad Database table entry stays offline until confirmed and reveals the bound session symbol", async ({ page }) =>
{
  const manager = await openProfile(page, "Database");
  await expect(manager.getByText("OrderCode · chooser · inherit display")).toBeVisible();
  await expect(manager.getByText("SymbolRef")).toBeVisible();
  await expect(manager.getByText("OmitFromBOM")).toBeVisible();
  expect(await calls(page)).toEqual([{ folder: false }, { folder: false, source: 0 }]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/profile-db.png" });
  }
  await authorize(page, manager.getByRole("button", { name: "Connect and import…" }));
  await expect(manager.getByRole("heading", { name: "Buffers/B42" })).toBeVisible();
  expect(await calls(page)).toEqual([{ folder: false }, { folder: false, source: 0 },
    { folder: false, source: 2 }, { folder: false, source: 2 }]);
  await manager.getByRole("button", { name: /Buffer.*Logic/ }).click();
  await expect(manager.getByText("In BOM · On board")).toBeVisible();
  await manager.getByRole("searchbox", { name: "Search parts" }).fill("BUF-42");
  await expect(manager.getByText("1–1 of 1")).toBeVisible();
  await manager.getByRole("button", { name: /Buffers\/B42/ }).click();
  await placeVariant(page, manager);
  expect(await reads(page)).toEqual(["Components"]);
});

test("KiCad HTTP uses explicit consent, imports only the chosen part, and disconnects without losing it", async ({ page }) =>
{
  const manager = await openProfile(page, "HTTP");
  const connect = manager.getByRole("button", { name: "Connect to library…" });
  await expect(connect).toBeEnabled();
  await expect(manager.getByText("https://parts.example")).toBeVisible();
  const status = { id: 2, action: { kind: "status" } };
  expect(await calls(page)).toEqual([{ folder: false }, { folder: false, source: 1 }, status]);
  await authorize(page, connect);
  await manager.getByRole("combobox", { name: "Category" }).selectOption("b");
  expect(await reads(page)).toEqual(["categories"]);
  await manager.getByRole("button", { name: "Browse parts" }).click();
  await manager.getByRole("combobox", { name: "Part", exact: true }).selectOption("42");
  const search = manager.getByRole("searchbox", { name: "Filter HTTP parts" });
  await search.fill("unknown");
  await expect(manager.getByText("No matching parts.")).toBeVisible();
  await search.fill("BUF-42");
  await expect(manager.getByText("Single non-inverting buffer")).toBeVisible();
  expect(await reads(page)).toEqual(["categories", "b"]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/profile-http.png" });
  }
  await manager.getByRole("button", { name: "Import part" }).click();
  await expect(manager.getByRole("heading", { name: "Line driver" })).toBeVisible();
  await manager.getByRole("button", { name: /Supplier catalogue/ }).click();
  await manager.getByRole("button", { name: "Disconnect" }).click();
  await expect(connect).toBeEnabled();
  await expect(search).toHaveCount(0);
  expect(await calls(page)).toEqual([{ folder: false }, { folder: false, source: 1 }, status,
    { id: 2, action: { kind: "connect" } }, { id: 2, action: { kind: "connect" } },
    { id: 2, action: { kind: "category", category: "b" } },
    { id: 2, action: { kind: "import", category: "b", part: "42" } }, status,
    { id: 2, action: { kind: "disconnect" } }]);
  await manager.getByRole("button", { name: /Line driver/ }).click();
  await placeVariant(page, manager);
  expect(await reads(page)).toEqual(["categories", "b", "42"]);
});
