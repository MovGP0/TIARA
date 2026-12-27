import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun, CurveDefinition } from "../src/analysis";
import type { processResultCurves } from "../src/bridge";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, initial: CurveDefinition[] = [])
{
  await mockTauri(page, ({ empty, initial }) =>
  {
    let definitions = initial;
    let saved: CurveDefinition[] = [];
    let modified = false;
    let documentId = "fixture";
    let revision = 1;
    let active = "source";
    let generation = 1;
    const snapshot = () => ({ ...structuredClone(empty), interactiveOwner: "fixture:[]", documentId, modified, name: "Filter.tsm" });
    // Synthetic transient with one new input value after the next run. Only
    // these exact test expressions are supported in the browser fixture.
    const raw = () => [[0, 0, 0], [1, 4 * generation, 2], [2, 5, 4], [3, 3, 3], [4, 0, 0]];
    function points(item: CurveDefinition): [number, number][]
    {
      return raw().map(([time, input, output]) =>
      {
        const x = item.xExpression === "In(t)" ? input : time;
        if (item.expression === "In(t)-Out(t)") { return [x, input - output]; }
        if (item.expression === "2*(In(t)-Out(t))") { return [x, 2 * (input - output)]; }
        if (item.expression === "Out(t)") { return [x, output]; }
        throw new Error("Missing signal in " + item.name);
      });
    }
    function status()
    {
      const common = { engine: "Built-in solver", summary: "Filter.tsm", sampleRevision: String(revision), curveWidth: 1 };
      const errors: string[] = [];
      const source: AnalysisRun = { ...common, id: "source", title: "Transient", domain: "time",
        table: { columns: ["time", "In", "Out"], rows: raw() }, postProcessor: { definitions, errors, sourceColumns: 3 } };
      const pages = [source];
      for (const item of definitions)
      {
        try
        {
          const values = points(item);
          if (item.xExpression)
          {
            pages.push({ ...common, id: "xy-" + item.name, domain: "sweep", title: "XY Plot - " + item.name, sampleRevision: undefined,
              table: { columns: [item.xExpression, item.name], rows: values },
              postProcessor: { sourceColumns: 0, trajectory: true, errors: [], definitions: [] } });
          }
          else
          {
            source.table.columns.push(item.name);
            source.table.rows.forEach((row, i) => row.push(values[i][1]));
          }
        }
        catch (error) { errors.push(String(error)); }
      }
      return structuredClone({ canRepeat: true, helpAvailable: true, sources: [], result: pages.find(p => p.id === active) ?? null,
        pages: active ? pages.map(({ title, id }) => ({ title, name: title, id, summary: common.summary })) : [] });
    }
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status") { return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis: status() }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "result_defaults") { return { curveWidth: 1, vectorStyle: 0 }; }
        if (command === "change_result_page") { active = (args.action as { id: string }).id; return status(); }
        if (command === "snapshot" && modified && Reflect.get(window, "failSnapshot")) { throw new Error("Refresh refused"); }
        if (command === "save_document") { saved = structuredClone(definitions); modified = false; return snapshot(); }
        if (command === "open_document")
        {
          definitions = structuredClone(saved); documentId = "reopened"; active = ""; modified = false; return snapshot();
        }
        if (command === "analysis_run" && (args.request as { type: string }).type === "repeat")
        {
          generation++; revision++; active = "source"; return status().result;
        }
        if (command === "process_result_curves")
        {
          const request = args.request as Parameters<typeof processResultCurves>[0];
          if (request.sampleRevision !== String(revision) || request.id !== active || active !== "source") { throw new Error("Wrong page"); }
          const old = request.edit ?? request.remove;
          const index = old ? definitions.findIndex(item => item.name === old) : definitions.length;
          if (index < 0 || request.selected.length) { throw new Error("Wrong function"); }
          const item = request.definitions[0];
          if (request.preview) { return { type: "preview", points: points(item) }; }
          if (request.remove)
          {
            if (item || Reflect.get(window, "dependency")) { throw new Error("Function is still required"); }
            definitions.splice(index, 1);
          }
          else
          {
            points(item);
            definitions[index] = item;
            if (item.xExpression) { active = "xy-" + item.name; }
          }
          modified = true; revision++;
          return { type: "applied", status: status() };
        }
        return snapshot();
      },
    } });
  }, { empty: emptySnapshot, initial });
  await page.goto("/");
  const showResults = page.getByRole("button", { name: "Open Analysis results", exact: true });
  await showResults.click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const close = results.getByRole("button", { name: "Close Analysis results" });
  const processor = results.getByRole("dialog", { name: "Post-processor" });
  async function process(name = "Evaluate...")
  {
    await results.getByRole("menuitem", { name: "Process", exact: true }).click();
    await results.getByRole("menuitem", { name, exact: true }).click();
  }
  const ok = processor.getByRole("button", { name: "OK", exact: true });
  const available = processor.getByRole("listbox", { name: "Available curves" });
  const edit = processor.getByRole("button", { name: "Edit function" });
  const remove = processor.getByRole("button", { name: "Delete function" });
  const line = processor.getByLabel("Line Edit", { exact: true });
  const preview = processor.getByRole("button", { name: "Preview", exact: true });
  const create = processor.getByRole("button", { name: "Create", exact: true });
  const dirty = page.locator(".editor-tab.active .dirty-dot");
  return { results, processor, process, ok, available, edit, remove, line, preview, create, close, showResults, dirty };
}

test("edit a project curve, save its XY trajectory and repeat with new samples after reopening", async ({ page }) =>
{
  const { results, processor, process: openProcess, ok, available, edit, line, preview, create, close, showResults, dirty } = await open(page);
  await openProcess();
  const name = processor.getByLabel("New function name");
  await name.fill("Drop");
  await line.fill("In(t)-Out(t)");
  await create.click();
  await expect(dirty).toHaveCount(0);
  await ok.click();
  await expect(results.getByLabel("Show Drop")).toBeChecked();
  await expect(dirty).toHaveCount(1);
  await openProcess("Add curves...");
  await available.selectOption({ label: "In" });
  await expect(edit).toBeDisabled();
  await available.selectOption({ label: "Drop" });
  await edit.click();
  await expect(line).toHaveValue("In(t)-Out(t)");
  await expect(processor.getByLabel("Function name", { exact: true })).toHaveValue("Drop");
  await line.fill("2*(In(t)-Out(t))");
  await preview.click();
  await expect(processor.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/project-functions.png" });
  }
  await ok.click();
  await openProcess();
  await name.fill("Trajectory");
  await processor.getByLabel("XY Plot").check();
  await processor.getByLabel("Line Edit - X Part").fill("In(t)");
  await processor.getByLabel("Line Edit - Y Part").fill("Out(t)");
  await create.click();
  await ok.click();
  const xy = results.getByRole("tab", { name: "XY Plot - Trajectory", exact: true });
  await expect(xy).toHaveAttribute("aria-selected", "true");
  await openProcess("Add curves...");
  await expect(processor).toContainText("Edit this XY plot on its original analysis page.");
  await processor.getByRole("button", { name: "Cancel" }).click();
  await close.click();
  await page.getByRole("button", { name: "Save circuit", exact: true }).click();
  await expect(dirty).toHaveCount(0);
  await page.getByRole("button", { name: "Open circuit", exact: true }).click();
  await expect(page.locator(".editor-tab.active")).toBeEnabled();
  await page.keyboard.press("Control+Alt+l");
  await showResults.click();
  await expect(xy).toBeVisible();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const row = results.getByRole("table", { name: "Analysis values" }).locator("tbody tr").nth(1).locator("td");
  await expect(row).toHaveText([1, 8, 2, 12].map(value => value.toPrecision(7)));
  await xy.click();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(row).toHaveText([8, 2].map(value => value.toPrecision(7)));
  await results.getByRole("tab", { name: "Transient", exact: true }).click();
  await openProcess();
  await available.selectOption({ label: "Trajectory · XY" });
  await edit.click();
  await expect(processor.getByLabel("Line Edit - X Part")).toHaveValue("In(t)");
  await expect(processor.getByLabel("Line Edit - Y Part")).toHaveValue("Out(t)");
  await processor.getByLabel("Line Edit - Y Part").fill("In(t)-Out(t)");
  await preview.click();
  await expect(processor.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/project-trajectory.png" });
  }
  await ok.click();
  await expect(xy).toHaveAttribute("aria-selected", "true");
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(row).toHaveText([8, 6].map(value => value.toPrecision(7)));
});

test("saved functions with missing inputs remain editable, deletion is confirmed and the next channel stays selected", async ({ page }) =>
{
  const { results, processor, process, ok, available, edit, remove, line } = await open(page, [
    { name: "Drop", expression: "Missing(t)" }, { name: "Output", expression: "Out(t)" },
  ]);
  await results.getByRole("button", { name: "Review functions…" }).click();
  await expect(processor.getByRole("alert")).toContainText("Missing signal in Drop");
  await available.selectOption({ label: "Drop · unavailable" });
  await edit.click();
  await expect(line).toHaveValue("Missing(t)");
  await line.fill("In(t)-Out(t)");
  await ok.click();
  await expect(results.getByRole("button", { name: "Review functions…" })).toHaveCount(0);
  await results.getByLabel("Select Output", { exact: true }).check();
  await process();
  await available.selectOption({ label: "Drop" });
  await remove.click();
  await expect(processor).toContainText("Delete Drop from this project?");
  await processor.getByRole("button", { name: "Cancel" }).click();
  await expect(results.getByLabel("Show Drop")).toBeChecked();
  await process();
  await available.selectOption({ label: "Drop" });
  await remove.click();
  const confirm = processor.getByRole("button", { name: "Delete", exact: true });
  await page.evaluate(() => Reflect.set(window, "dependency", true));
  await confirm.click();
  await expect(processor.getByRole("alert")).toContainText("Function is still required");
  await page.evaluate(() => { Object.assign(window, { dependency: false, failSnapshot: true }); });
  await confirm.click();
  await expect(results.getByLabel("Show Drop")).toHaveCount(0);
  await expect(results.getByLabel("Select Output", { exact: true })).toBeChecked();
  await expect(results.getByRole("alert")).toContainText("Function changes applied, but refreshing the circuit failed.");
});
