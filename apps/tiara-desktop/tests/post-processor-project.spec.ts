import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun, CurveDefinition } from "../src/analysis";
import type { processResultCurves } from "../src/bridge";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, initial: CurveDefinition[] = [], domain: "time" | "sweep" = "time")
{
  await mockTauri(page, ({ empty, initial, domain }) =>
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
      return raw().map(([time, input, output], index) =>
      {
        const x = item.xExpression === "In(t)" ? input : time;
        if (item.expression === "smooth(abs(In(t)-Out(t)),5)")
        {
          const window = raw().slice(Math.max(0, index - 2), index + 3);
          return [x, window.reduce((sum, [, a, b]) => sum + Math.abs(a - b), 0) / window.length];
        }
        if (item.expression === "median(In,3)") { return [x, [2, 4, 4, 3, 1.5][index]]; }
        if (item.expression === "highpass(1,1e3)") { return [x, 0]; }
        if (item.expression === "lowpass(1,1000)") { return [x, 1]; }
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
      const source: AnalysisRun = { ...common, id: "source", title: domain === "time" ? "Transient" : "DC transfer", domain,
        table: { columns: [domain === "time" ? "time" : "V1", "In", "Out"], rows: raw() }, postProcessor: { definitions, errors, sourceColumns: 3 } };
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
  }, { empty: emptySnapshot, initial, domain });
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

test("moving average keeps the original samples and restores its expression and window after a project reload", async ({ page }) =>
{
  const { results, processor, process: openProcess, line, preview, create, ok, dirty, close, showResults, available, edit } = await open(page);
  await openProcess();
  const method = processor.getByLabel("Signal filter", { exact: true });
  const windowSize = processor.getByLabel("Window (samples)", { exact: true });
  await line.fill("abs(In(t)-Out(t))");
  await method.selectOption("smooth");
  await expect(line).toHaveValue("smooth(abs(In(t)-Out(t)),5)");
  await processor.getByLabel("New function name").fill("MeanDrop");
  for (const invalid of ["1", "4", "1003", "5.5"])
  {
    await windowSize.fill(invalid);
    await expect(processor.getByRole("alert")).toContainText("odd number from 3 to 1001");
    await expect(create).toBeDisabled();
  }
  await windowSize.fill("5");
  await preview.click();
  await expect(processor.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(dirty).toHaveCount(0);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/result-filter.png" });
  }
  await create.click();
  await ok.click();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const rows = results.getByRole("table", { name: "Analysis values" }).locator("tbody tr");
  await expect(rows.first().locator("td")).toHaveText([0, 0, 0, 1].map(n => n.toPrecision(7)));
  await expect(rows.nth(1).locator("td")).toHaveText([1, 4, 2, 0.75].map(n => n.toPrecision(7)));
  await expect(rows.nth(2).locator("td")).toHaveText([2, 5, 4, 0.6].map(n => n.toPrecision(7)));
  await expect(rows.last().locator("td")).toHaveText([4, 0, 0, 1 / 3].map(n => n.toPrecision(7)));
  await close.click();
  await page.getByRole("button", { name: "Save circuit", exact: true }).click();
  await expect(dirty).toHaveCount(0);
  await page.getByRole("button", { name: "Open circuit", exact: true }).click();
  await expect(page.locator(".editor-tab.active")).toBeEnabled();
  await page.keyboard.press("Control+Alt+l");
  await showResults.click();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(rows.nth(1).locator("td")).toHaveText([1, 8, 2, 7 / 4].map(n => n.toPrecision(7)));
  await openProcess();
  await available.selectOption({ label: "MeanDrop" });
  await edit.click();
  await expect(method).toHaveValue("smooth");
  await expect(windowSize).toHaveValue("5");
  await expect(line).toHaveValue("smooth(abs(In(t)-Out(t)),5)");
  await method.selectOption("median");
  await windowSize.fill("3");
  await expect(line).toHaveValue("median(abs(In(t)-Out(t)),3)");
  await method.selectOption("");
  await expect(line).toHaveValue("abs(In(t)-Out(t))");
});

test("transient RC filters preserve cutoff units and reject nested, XY and invalid expressions", async ({ page }) =>
{
  const { processor, process, line, preview, ok, edit, available } = await open(page, [
    { name: "Filtered", expression: "lowpass(1,1000)" },
  ]);
  await process();
  await available.selectOption({ label: "Filtered" });
  await edit.click();
  const method = processor.getByLabel("Signal filter", { exact: true });
  const cutoff = processor.getByLabel("Cutoff (Hz)", { exact: true });
  await expect(method).toHaveValue("lowpass");
  await expect(cutoff).toHaveValue("1000");
  await preview.click();
  await expect(processor.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await method.selectOption("highpass");
  await expect(processor.getByRole("img")).toHaveCount(0);
  for (const invalid of ["0", "-1", "1k", "1e500"])
  {
    await cutoff.fill(invalid);
    await expect(processor.getByRole("alert")).toContainText("positive cutoff in Hz");
    await expect(ok).toBeDisabled();
  }
  await line.fill("1 + smooth(In(t),3)");
  await expect(processor.getByRole("alert")).toContainText("single outer filter");
  await line.fill("Smooth(t)+Median(t)+lowpass(t)+highpass(t)");
  await expect(method).toHaveValue("");
  await expect(preview).toBeEnabled();
  await line.fill("smooth(V_L[3,1](t)-Median(t),5)");
  await expect(method).toHaveValue("smooth");
  await expect(processor.getByLabel("Window (samples)")).toHaveValue("5");
  await expect(preview).toBeEnabled();
  await method.selectOption("");
  await expect(line).toHaveValue("V_L[3,1](t)-Median(t)");
  await line.fill("lowpass(median(Out(t),3),1000)");
  await expect(processor.getByRole("alert")).toContainText("one filter at a time");
  await line.fill("highpass(1,1000)");
  await processor.getByLabel("XY Plot").check();
  await expect(method).toHaveCount(0);
  await expect(processor.getByRole("alert")).toContainText("Turn off XY Plot");
  await expect(preview).toBeDisabled();
  await processor.getByLabel("XY Plot").uncheck();
  await cutoff.fill("1e3");
  await expect(line).toHaveValue("highpass(1,1e3)");
  await ok.click();
  await process();
  await available.selectOption({ label: "Filtered" });
  await edit.click();
  await expect(method).toHaveValue("highpass");
  await expect(cutoff).toHaveValue("1e3");
});

test("DC filter control allows median and moving average only and inserts the selected trace", async ({ page }) =>
{
  const { processor, process, line, preview, create, available, ok, results } = await open(page, [], "sweep");
  await process();
  const method = processor.getByLabel("Signal filter", { exact: true });
  await expect(method.locator('option[value="lowpass"]')).toHaveJSProperty("disabled", true);
  await expect(method.locator('option[value="highpass"]')).toHaveJSProperty("disabled", true);
  await line.fill("lowpass(In,1000)");
  await expect(processor.getByRole("alert")).toContainText("require a transient analysis");
  await expect(preview).toBeDisabled();
  await line.fill("");
  await method.selectOption("smooth");
  await expect(processor.getByRole("alert")).toContainText("select a signal");
  await available.selectOption({ label: "In" });
  await processor.getByRole("button", { name: "Add curve", exact: true }).click();
  await expect(line).toHaveValue("smooth(In,5)");
  await method.selectOption("median");
  await processor.getByLabel("Window (samples)").fill("3");
  await expect(line).toHaveValue("median(In,3)");
  await create.click();
  await ok.click();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const row = results.getByRole("table", { name: "Analysis values" }).locator("tbody tr").nth(2);
  await expect(row.locator("td")).toHaveText([2, 5, 4, 4].map(n => n.toPrecision(7)));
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
