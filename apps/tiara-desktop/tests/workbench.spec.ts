import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fitCamera, GRID, snap, worldPoint, zoomAt } from "../src/geometry";
import { emptySnapshot } from "../src/types";
import type { Edit } from "../src/types";
import type { AnalysisRun, NativeTransientStatus, TransientSettings } from "../src/analysis";
import mainReference from "../src/reference/main-ui.json" with { type: "json" };
import { menuCoverage, referenceEntries, referenceMenus, referenceShortcut } from "../src/referenceMenus";

// TAURI-MENU-MIGRATION-001: preserve the complete reference surface.
test("all reference menu roots are present in main order", async ({ page }) =>
{
  await mockNative(page);
  const roots = page.getByRole("menubar", { name: "Main menu" }).locator(":scope > .menu-root > button");
  await expect(roots).toHaveText(referenceEntries().filter((item) => item.visible).map((item) => item.label));
  expect(mainReference.counts).toMatchObject({ menuEntries: 326, visibleRoots: 9, windows: 58 });
  expect(mainReference.componentGroups).toHaveLength(15);
});

test("reference submenus preserve IDs, shortcuts and nested keyboard navigation", async ({ page }) =>
{
  await mockNative(page);
  const file = page.getByRole("menuitem", { name: "File", exact: true });
  await file.focus(); await page.keyboard.press("ArrowDown");
  await expect(page.locator('[data-command-id="mnNew"]')).toBeFocused();
  await expect(page.locator('[data-command-id="mnNew"] kbd')).toHaveText("Ctrl+N");
  const exportItem = page.locator('[data-command-id="Export"]');
  await exportItem.focus(); await page.keyboard.press("ArrowRight");
  await expect(exportItem).toHaveAttribute("aria-expanded", "true");
  await expect(page.getByRole("menu", { name: "Export", exact: true })).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(exportItem).toBeFocused();
  await expect(page.getByRole("menu", { name: "Export", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape"); await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(file).toBeFocused();
});

test("Help and F1 open TIARA without a local help file, and GitHub commands send only fixed destinations", async ({ page }) =>
{
  await mockNative(page);
  const menu = page.getByRole("menuitem", { name: "Help", exact: true });
  await menu.click();
  const contents = page.locator('[data-command-id="Contents"]');
  await expect(contents.locator("kbd")).toHaveText("F1");
  await contents.click();
  await page.keyboard.press("Shift+F1");
  await page.keyboard.down("F1");
  await page.keyboard.down("F1");
  await page.keyboard.up("F1");
  await menu.click();
  await page.getByRole("menuitem", { name: "Component Help" }).click();
  const labels = ["TIARA wiki", "Source code", "MIT license", "Downloads"];
  for (const label of labels)
  {
    await menu.click();
    await page.getByRole("menuitem", { name: "TIARA on GitHub" }).hover();
    const links = page.getByRole("menu", { name: "TIARA on GitHub" }).getByRole("menuitem");
    await expect(links).toHaveText(labels);
    const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
    if (screenshots && label === "TIARA wiki")
    {
      await page.screenshot({ path: join(screenshots, "tiara-help.png"), clip: { x: 0, y: 0, width: 1200, height: 380 } });
    }
    await links.filter({ hasText: label }).click();
  }
  await expect.poll(() => page.evaluate(() => (window as unknown as {
    __testCalls: { command: string; args: unknown }[];
  }).__testCalls.filter(({ command }) => command === "open_website" || command === "help_contents"))).toEqual([
    { command: "help_contents", args: {} },
    { command: "help_contents", args: {} },
    { command: "help_contents", args: {} },
    { command: "open_website", args: { website: "wiki" } },
    { command: "open_website", args: { website: "repository" } },
    { command: "open_website", args: { website: "license" } },
    { command: "open_website", args: { website: "downloads" } },
  ]);
});

test("File New creates a native circuit and the macro and example routes remain distinct", async ({ page }) =>
{
  await mockNative(page);
  const file = page.getByRole("menuitem", { name: "File", exact: true });
  for (const id of ["mnNew", "draft-new-tiara-macro", "draft-example"])
  {
    await file.click();
    await page.locator(`[data-command-id="${id}"]`).click();
  }
  await expect.poll(() => page.evaluate(() => (window as unknown as {
    __testCalls: { command: string; args: unknown }[];
  }).__testCalls.filter((call) => call.command === "new_document").map((call) => call.args))).toEqual([
    { kind: "native" }, { kind: "macro" }, { kind: "example" },
  ]);
});

test("reference coverage keeps unconnected commands pending and rejects unknown bindings", () =>
{
  const actions = { mnNew: { run: () => {} }, Save: {} };
  const coverage = menuCoverage(actions);
  expect(coverage).toHaveLength(mainReference.counts.runtimeCommandsAndSubmenus);
  expect(coverage.filter((item) => item.state === "connected").map((item) => item.id)).toEqual(["mnNew"]);
  expect(coverage.find((item) => item.id === "Save")?.state).toBe("pending");
  expect(referenceMenus(actions)[0].items.find((item) => item.id === "Save")?.disabled).toBe(true);
  expect(() => referenceMenus({ wrongCommand: { run: () => {} } })).toThrow("Unknown reference menu command");
});

test("retired commands stay hidden and unavailable leaves cannot acquire shortcuts", () =>
{
  const hidden = [
    "mnNodeNumbers", "mnChangeBitmap", "mnTransientStatistics", "mnSetCompValueLimits",
    "mnDetailedDCAll", "mnDetailedDCSingle", "mnACDCAutotest", "mnHBAnalysis",
    "HelponSchematicEditor1", "CheckforUpdates", "mnGettingStarted",
    "DCPowerSupply", "ParameterAnalyzer", "mnFilterDesignNew", "mnCreateMacroBox",
    "mnTIAnalogeLabDesignTools", "mnTinaTIFAQ", "mnRequestTISampleParts",
  ];
  const unavailable = [
    "ImportTINA", "ImportPalmtopCircuit", "ImportPSpice", "ImportDigit", "ImportEDIF",
    "mnAIAssistant", "mnBreadBoardViewNew", "mnBreadBoardViewContinue",
  ];
  const actions = Object.fromEntries([...hidden, ...unavailable].map(id => [id, { run: () => {} }]));
  type Items = ReturnType<typeof referenceMenus>[number]["items"];
  const flatten = (items: Items): Items => items.flatMap(item => [item, ...flatten(item.children ?? [])]);
  for (const insideMacro of [false, true])
  {
    for (const interactiveRunning of [false, true])
    {
      const state = { insideMacro, interactiveRunning };
      const coverage = menuCoverage(actions, state);
      const items = referenceMenus(actions, {}, state).flatMap(menu => flatten(menu.items));
      for (const id of ["mnInterlinkontheWeb", "wwwilinkcojp", "wwwilinkcojptina"])
      {
        expect(coverage.some(row => row.id === id), id).toBe(false);
      }
      for (const id of hidden)
      {
        expect(coverage.find(row => row.id === id), id).toMatchObject({ visible: false });
        expect(items.some(item => item.id === id), id).toBe(false);
      }
      const disabled = coverage.filter(row => row.state === "referenceUnavailable");
      expect(disabled.map(row => row.id).sort()).toEqual([...unavailable].sort());
      for (const row of disabled)
      {
        expect(items.find(item => item.id === row.id), row.id).toMatchObject({ disabled: true });
      }
      const modifiers = { ctrlKey: true, altKey: false, metaKey: false };
      expect(referenceShortcut({ ...modifiers, key: "F7", shiftKey: false }, state, actions)).toBeUndefined();
      expect(referenceShortcut({ ...modifiers, key: "a", shiftKey: true }, state, actions)).toBeUndefined();
    }
  }
});

test("vendor account and remote file commands stay hidden in every editor mode", () =>
{
  const excluded = [
    "mnCloud", "mnLoginToCloud", "mnLogoutFromCloud", "mnUploadToCloud",
    "mnDownloadFromCloud", "mnOpenFileFromWeb"
  ];
  const flatten = (entries: ReturnType<typeof referenceEntries>): ReturnType<typeof referenceEntries> =>
    entries.flatMap((entry) => [entry, ...flatten(entry.children)]);
  for (const insideMacro of [false, true])
  {
    for (const interactiveRunning of [false, true])
    {
      const entries = flatten(referenceEntries({ insideMacro, interactiveRunning }));
      for (const id of excluded)
      {
        expect(entries.find((entry) => entry.id === id), id).toMatchObject({ visible: false, shortcut: null });
      }
    }
  }
});

test("runtime visibility and dynamic languages follow main without completing pending commands", () =>
{
  const flatten = (entries: ReturnType<typeof referenceEntries>): ReturnType<typeof referenceEntries> => entries.flatMap((entry) => [entry, ...flatten(entry.children)]);
  const initial = flatten(referenceEntries());
  expect(initial.find((entry) => entry.id === "mnCloud")?.visible).toBe(false);
  expect(initial.find((entry) => entry.id === "mnLanguage")?.children).toHaveLength(10);
  expect(initial.find((entry) => entry.id === "mn2DView")?.visible).toBe(true);
  expect(initial.find((entry) => entry.id === "mnStopInteractive")?.visible).toBe(false);
  expect(initial.find((entry) => entry.id === "mnCloseMacro")?.visible).toBe(false);
  const active = flatten(referenceEntries({ insideMacro: true, interactiveRunning: true }));
  expect(active.find((entry) => entry.id === "mnStartInteractive")?.visible).toBe(false);
  expect(active.find((entry) => entry.id === "mnStopInteractive")?.visible).toBe(true);
  expect(active.find((entry) => entry.id === "mnCloseMacro")?.visible).toBe(true);
  const coverage = menuCoverage({});
  expect(coverage.find((entry) => entry.id === "ImportPSpice")?.state).toBe("referenceUnavailable");
  expect(coverage.find((entry) => entry.id === "mnLanguage.de")?.state).toBe("pending");
  const commands = referenceMenus({ ImportPSpice: { run: () => {} } });
  const imports = commands[0].items.find((entry) => entry.id === "Import")!;
  expect(imports.children?.find((entry) => entry.id === "ImportPSpice")?.disabled).toBe(true);
  const event = { key: "n", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  expect(referenceShortcut(event)).toBe("mnNew");
  expect(referenceShortcut(event, { insideMacro: false, interactiveRunning: false }, { mnNew: { hidden: true } })).toBeUndefined();
});

test("every reachable reference menu level retains item order and stays inside the viewport", async ({ page }) =>
{
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 900, height: 620 });
  await mockNative(page);
  interface Entry { id: string; label: string; visible: boolean; separator: boolean; enabled: boolean; children: Entry[] }
  function groupedView(entries: Entry[]): Entry[]
  {
    const item = (id: string, children: Entry[] = []): Entry =>
      ({ id, label: id, visible: true, separator: id === "-", enabled: true, children });
    const command = (id: string) => entries.find(entry => entry.id === id && entry.visible)!;
    const separator = item("-");
    const language = entries.filter(entry => entry.id === "mnLanguage" && entry.visible);
    const groups = [
      item("view-tools", [command("mnComponentBar"), item("view-templates"), item("view-groups"), item("view-properties"), item("view-results"),
        separator, command("mnFaultManager")]),
      item("view-appearance", [command("mnToolBar"), ...language, separator, item("theme-light"), item("theme-dark"),
        item("theme-contrast"), separator, item("sheet-black"), item("plot-black")]),
      item("view-editor", [command("mnNormalView"), command("mnPageLayoutView"), separator,
        command("mnGrid"), command("mnPinMarkers"), command("mnAppendValueToLabel"), command("mnAppendUnitToLabel"),
        command("mnAppendToleranceToLabel"), command("mnShowLabels"), command("mnShowWireIDs"), command("mnPackageNumbers"),
        separator, command("mnBreadBoardView"), command("mn2DView"), separator,
        ...entries.filter(entry => entry.id === "mnTransientStatistics" && entry.visible), command("mnShowDigitalNodeStates")]),
      separator, command("Zoom"), command("mnRedraw"), item("view-analysis-results"),
      separator, item("draft-drawing-preferences"), command("mnEditorOptions"),
    ];
    // Check the reference IDs as a multiset so a repeated command cannot replace a missing one.
    const ids = (rows: Entry[]): string[] => rows.filter(row => row.visible && !row.separator)
      .flatMap(row => [row.id, ...ids(row.children)]);
    const reference = ids(entries);
    expect(ids(groups).filter(id => reference.includes(id)).sort()).toEqual(reference.sort());
    return groups;
  }
  async function check(entries: Entry[], popupId: string, rootId?: string)
  {
    const popup = page.locator(`[id="${popupId}"]`);
    const visible = (rootId === "View" ? groupedView(entries) : entries).filter((item) => item.visible);
    const ids = await popup.locator(":scope > button").evaluateAll((items) => items.map((item) => item.getAttribute("data-command-id")));
    const expected = visible.filter((item) => !item.separator).map((item) => item.id);
    if (rootId === "mnFile") { expected.push("recover-autosave"); }
    if (rootId === "mnTM")
    {
      const after = expected.indexOf("mnConfigFPGA") + 1;
      expect(after).toBeGreaterThan(0);
      expected.splice(after, 0, "draft-fpga-project");
      await expect(popup.locator(':scope > [data-command-id="mnConfigFPGA"] + button')).toHaveAttribute("data-command-id", "draft-fpga-project");
    }
    expect(ids.filter(id => id && (!id.startsWith("draft-") || id === "draft-fpga-project" || rootId === "View"))).toEqual(expected);
    const extraSeparator = rootId && ["mnFile", "mnAnalysis", "mnTM"].includes(rootId);
    await expect(popup.getByRole("separator")).toHaveCount(visible.filter((item) => item.separator).length + Number(!!extraSeparator));
    if (rootId === "View" || rootId?.startsWith("view-"))
    {
      expect(await popup.locator(":scope > *").evaluateAll(rows => rows.map(row =>
        row.getAttribute("role") === "separator" ? "-" : row.getAttribute("data-command-id"))))
        .toEqual(visible.map(item => item.separator ? "-" : item.id));
    }
    if (rootId === "view-tools")
    {
      await expect(popup.getByRole("menuitemcheckbox").locator(".menu-caption")).toHaveText(["Components", "Templates", "Groups", "Properties", "Results", "Exam Manager"]);
    }
    if (rootId === "Zoom")
    {
      await expect(popup.locator('[data-command-id="mnZoomWindow"]')).toHaveAttribute("aria-checked", "false");
    }
    const bounds = (await popup.boundingBox())!;
    expect(bounds.x).toBeGreaterThanOrEqual(7);
    expect(bounds.y).toBeGreaterThanOrEqual(7);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(893);
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(613);
    for (const entry of visible.filter((item) => !item.separator && item.enabled && item.children.some((child) => child.visible)))
    {
      const row = popup.locator(`[data-command-id="${entry.id}"]`);
      await row.hover();
      await expect(row).toHaveAttribute("aria-expanded", "true");
      const childId = (await row.getAttribute("aria-controls"))!;
      await check(entry.children, childId, entry.id);
      await page.locator(`[id="${childId}"]`).focus();
      await page.keyboard.press("Escape");
      await expect(page.locator(`[id="${childId}"]`)).toHaveCount(0);
    }
  }
  for (const root of referenceEntries().filter((item) => item.visible))
  {
    const button = page.locator(`.menu-root > [data-command-id="${root.id}"]`);
    await button.click();
    await check(root.children, (await button.getAttribute("aria-controls"))!, root.id);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }
});

async function viewGroup(page: Page, group: "editor" | "appearance")
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator(`[data-command-id="view-${group}"]`).click();
}

test("reference view checkboxes and zoom commands change the actual sheet", async ({ page }) =>
{
  await mockNative(page);
  const view = page.getByRole("menuitem", { name: "View", exact: true });
  for (const [id, target] of [
    ["mnGrid", ".grid-fill"], ["mnPinMarkers", '.part .pin'],
    ["mnShowLabels", ".part-label"], ["mnAppendValueToLabel", ".part-value"],
  ])
  {
    await viewGroup(page, "editor");
    const item = page.locator(`[data-command-id="${id}"]`);
    await expect(item).toHaveAttribute("aria-checked", "true"); await item.click();
    await expect(page.locator(target).first()).not.toBeVisible();
    await viewGroup(page, "editor"); await expect(item).toHaveAttribute("aria-checked", "false"); await item.click();
    await expect(page.locator(target).first()).toBeVisible();
  }
  await viewGroup(page, "appearance"); await page.locator('[data-command-id="mnToolBar"]').click();
  await expect(page.getByLabel("Editor toolbar")).toHaveCount(0);
  await viewGroup(page, "appearance"); await page.locator('[data-command-id="mnToolBar"]').click();
  await expect(page.getByLabel("Editor toolbar")).toBeVisible();
  for (const [id, scale] of [["ZoomIn", "1.25"], ["ZoomOut", "1"], ["ZoomNormal", "1"]])
  {
    await view.click(); await page.locator('[data-command-id="Zoom"]').hover();
    await page.locator(`[data-command-id="${id}"]`).click();
    await expect(page.locator(".schematic")).toHaveAttribute("data-zoom", scale);
  }
  await page.keyboard.press("Alt+f");
  await expect(page.locator('[data-command-id="mnNew"]')).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.locator('[data-command-id="draft-example"]')).toBeFocused();
  await page.keyboard.press("Escape");
});

test("the reference DC command invokes the native solver through its nested menu", async ({ page }) =>
{
  await mockNative(page);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await page.locator('[data-command-id="CalculateOperatingPoint"]').click();
  await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText("5.000000");
  expect(await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: unknown }[] }).__testCalls.filter((call) => call.command === "analysis_run"))).toEqual([{ command: "analysis_run", args: { request: { type: "operatingPoint" } } }]);
});

test("Faults enabled toggles the analysis preference without editing the native sheet", async ({ page }) =>
{
  await mockNative(page, { nativeDc: "ready" });
  const analysis = page.getByRole("menuitem", { name: "Analysis", exact: true });
  const faults = page.getByRole("menuitemcheckbox", { name: "Faults enabled", exact: true });
  for (const enabled of [false, true])
  {
    await analysis.click();
    await expect(faults).toHaveAttribute("aria-checked", String(enabled));
    await expect(faults).toBeEnabled();
    if (enabled && process.env.TIARA_TEXT_SCREENSHOTS)
    {
      await faults.hover();
      await page.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/faults-enabled.png"});
    }
    await faults.click();
    await expect(page.getByLabel("Unsaved changes")).toHaveCount(0);
  }
  await analysis.click();
  await expect(faults).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Escape");
  const changes = await page.evaluate(() => (window as unknown as {
    __testCalls: { command: string; args: { switch?: string; toggle?: boolean } }[]
  }).__testCalls.filter(call => call.command === "analysis_switch" && call.args.toggle));
  expect(changes.map(call => call.args.switch)).toEqual(["faults", "faults"]);
});

test("a TSC can run DC from the toolbar, the Analysis menu, and the repeat shortcut", async ({ page }) =>
{
  await mockNative(page, { nativeDc: "ready" });
  const analysis = page.getByRole("menuitem", { name: "Analysis", exact: true });
  const button = page.getByRole("button", { name: "Run DC", exact: true });
  await analysis.click();
  await expect(page.locator('[data-command-id="RunLastSimulation"]')).toBeDisabled();
  await page.keyboard.press("Escape");
  await button.click();
  await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText("8.000000");

  await analysis.click();
  await expect(page.locator('[data-command-id="RunLastSimulation"]')).toBeEnabled();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await page.locator('[data-command-id="DCTransferCharacteristic"]').click();
  const sweep = page.getByRole("dialog", { name: "DC Transfer Characteristic" });
  await expect(sweep).toBeVisible();
  await sweep.getByRole("button", { name: "Cancel" }).click();
  await analysis.click();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await page.locator('[data-command-id="CalculateOperatingPoint"]').click();
  await expect(button).toBeEnabled();
  await page.keyboard.press("Control+Alt+l");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: unknown }[] }).__testCalls
    .filter((call) => call.command === "analysis_run").map((call) => call.args))).toEqual([
    { request: { type: "operatingPoint" } }, { request: { type: "operatingPoint" } }, { runId: expect.any(String), request: { type: "repeat" } },
  ]);
});

test("a TSC DC preflight error identifies the saved setting and leaves Repeat disabled", async ({ page }) =>
{
  await mockNative(page, { nativeDc: "unsupported" });
  await page.getByRole("button", { name: "Run DC", exact: true }).click();
  await expect(page.getByText("Saved native analysis mode Parameter stepping requires a multiple-case analysis.", { exact: false })).toBeVisible();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await expect(page.locator('[data-command-id="RunLastSimulation"]')).toBeDisabled();
});

test("native TSC transient uses saved settings, accepts a shortcut run and enables Repeat", async ({ page }) =>
{
  const saved: TransientSettings = { startDisplay: "0", endDisplay: "20u", startingPoint: "calculateOperatingPoint",
    drawExcitation: true, useSwitchModel: false, integration: { method: "gear", order: 2 } };
  await mockNative(page, { nativeTransient: { type: "ready", settings: saved } });
  const analysis = page.getByRole("menuitem", { name: "Analysis", exact: true });
  await analysis.click();
  await page.locator('[data-command-id="Transient"]').click();
  const dialog = page.getByRole("dialog", { name: "Transient Analysis" });
  await expect(dialog.getByLabel("Start display [s]")).toHaveValue("0");
  await expect(dialog.getByLabel("End display [s]")).toHaveValue("20u");
  await expect(dialog.getByRole("radio", { name: "Calculate operating point" })).toBeChecked();
  await expect(dialog.getByLabel("Draw excitation")).toBeChecked();
  await expect(dialog.getByLabel("Integration method")).toHaveValue("gear");
  await expect(dialog.getByLabel("Integration order").locator("option")).toHaveCount(6);
  await dialog.getByLabel("End display [s]").fill("0");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog.getByRole("alert")).toContainText("End display must be greater");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByLabel("Unsaved changes")).toHaveCount(0);
  await analysis.click();
  await expect(page.locator('[data-command-id="RunLastSimulation"]')).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+Alt+t");
  await expect(dialog.getByLabel("End display [s]")).toHaveValue("20u");
  await dialog.getByLabel("End display [s]").fill("30u");
  await dialog.getByLabel("Integration method").selectOption("trapezoidal");
  await expect(dialog.getByLabel("Integration order").locator("option")).toHaveCount(2);
  await dialog.getByLabel("Integration order").selectOption("1");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(page.getByRole("checkbox", { name: "Excitation V(VG1)", exact: true })).toBeChecked();
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await analysis.click();
  const repeat = page.locator('[data-command-id="RunLastSimulation"]');
  await expect(repeat).toBeEnabled();
  await repeat.click();
  await expect(page.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: unknown }[] }).__testCalls.filter((call) => call.command === "analysis_run"))).toEqual([
    { command: "analysis_run", args: { request: { type: "transient", settings: { ...saved, endDisplay: "0" } } } },
    { command: "analysis_run", args: { request: { type: "transient", settings: { ...saved, endDisplay: "30u", integration: { method: "trapezoidal", order: 1 } } } } },
    { command: "analysis_run", args: { runId: expect.any(String), request: { type: "repeat" } } },
  ]);
  await analysis.click();
  await page.locator('[data-command-id="Transient"]').click();
  await expect(dialog.getByLabel("End display [s]")).toHaveValue("30u");
  await expect(dialog.getByLabel("Integration method")).toHaveValue("trapezoidal");
  await expect(dialog.getByLabel("Integration order")).toHaveValue("1");
  await dialog.getByLabel("Draw excitation").uncheck();
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("checkbox", { name: "Excitation V(VG1)", exact: true })).toHaveCount(0);
  await expect(page.getByRole("checkbox", { name: "V(2)", exact: true })).toBeChecked();
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Save"]').click();
  await expect(page.getByLabel("Unsaved changes")).toHaveCount(0);
});

test("a TSC with invalid saved transient settings reports the field at the command", async ({ page }) =>
{
  const message = "Saved End display must be a finite time greater than Start display.";
  await mockNative(page, { nativeTransient: { type: "unavailable", message } });
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="Transient"]').click();
  await expect(page.getByText(message, { exact: true })).toBeVisible();
  await expect(page.getByRole("dialog", { name: "Transient Analysis" })).toHaveCount(0);
});

test("native TSC schematics can start both Fourier workflows", async ({ page }) =>
{
  await mockNative(page, { nativeDc: "ready" });
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="FourierAnalysis"]').hover();
  await expect(page.locator('[data-command-id="FourierSeries"]')).toBeEnabled();
  await expect(page.locator('[data-command-id="FourierSpectrum"]')).toBeEnabled();
});

test("the native global parameter editor applies definitions through the Analysis menu", async ({ page }) =>
{
  await mockTauri(page, (state) =>
  {
    let rows = [{ id: "row-0", name: "Gain", value: "-10", visible: true }];
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action?: { type: string; rows: typeof rows } } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_global_parameters") { return { session: "native-parameters", rows, lockedNames: [], canApply: true, canPlace: false }; }
        if (command === "change_global_parameters" && args.action?.type === "accept")
        {
          rows = args.action.rows;
          state.modified = true;
          return { document: state, results: [], closed: true, changed: true };
        }
        return structuredClone(state);
      },
    } });
  }, { ...emptySnapshot, format: "tsc" });
  await page.goto("/");
  const openParameters = async () =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="mnSetGlobalParameters"]').click();
  };
  await openParameters();
  const dialog = page.getByRole("dialog", { name: "Global Parameter Editor" });
  await expect(dialog.getByLabel("Parameter name 1")).toHaveValue("Gain");
  await expect(dialog.getByRole("button", { name: "Add to schematic" })).toBeDisabled();
  await dialog.getByLabel("Parameter value 1").fill("-12");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await openParameters();
  await expect(dialog.getByLabel("Parameter value 1")).toHaveValue("-12");
});

const tauriConfig = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8")) as {
  app: { security: { devCsp: string; csp: string } };
};

async function mockNative(page: Page, options: {
  pageLayout?: boolean; nativeDc?: "ready" | "unsupported"; nativeTransient?: NativeTransientStatus; viewWriteError?: boolean;
} = {})
{
  // Mock only the Tauri transport. Rust tests independently prove document
  // edits, undo, native persistence and actual solver output.
  await mockTauri(page, ({ pageLayout: initialPageLayout, nativeDc, nativeTransient, viewWriteError }) =>
  {
    let pageLayout = initialPageLayout ?? false;
    let language = "French";
    let pcbLibrary = "ALTIUM";
    let wireIds = false;
    let acceptedTransient: TransientSettings | undefined;
    let transientResult: AnalysisRun | null = null;
    let transientRun = 0;
    const analysisSwitches: Record<string, boolean> = {
      faults: false, stress: false, powerDissipation: false,
      mcuDebugger: false, hdlDebugger: false, fastAnalytic: false,
    };
    const state = {
      name: "Test circuit", modified: false, canUndo: false, canRedo: false, access: "edit", selected: [] as number[], notices: [], wires: [] as unknown[],
      format: nativeDc || nativeTransient ? "tsc" : "tsm", symbols: [], canPaste: false, shapes: [], notes: [],
      parts: [
        { id: 1, kind: "R", label: "R1", value: "1k", at: { x: 14, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
        { id: 2, kind: "C", label: "C1", value: "100n", at: { x: 30, y: 24 }, rotation: "Quarter", mirrored: false, hidden: false, locked: false, pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
      ],
    };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, {
      isTauri: true,
      __testCalls: calls,
      __TAURI_INTERNALS__: {
        invoke: async (command: string, args: Record<string, unknown> = {}) =>
        {
          calls.push({ command, args });
          if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
          if (command === "page_layout") { return pageLayout; }
          if (command === "editor_language") { return language; }
          if (command === "pcb_library") { return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "TINAPCB1") { pcbLibrary = "TINA"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "AltiumPCBProject1") { pcbLibrary = "ALTIUM"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "ORCADPCB1") { pcbLibrary = "ORCAD"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "PCADPCB1") { pcbLibrary = "PCAD"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "PROTELPCB1") { pcbLibrary = "PROTEL"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "REDACPCB1") { pcbLibrary = "REDAC"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "TANGOPCB1") { pcbLibrary = "TANGO"; return pcbLibrary; }
          if (command === "select_pcb_library" && args.command === "EDSPCB1") { pcbLibrary = "EDS"; return pcbLibrary; }
          if (command === "wire_ids") { return wireIds; }
          if (command === "analysis_switch")
          {
            const key = args.switch;
            if (typeof key !== "string" || !Object.prototype.hasOwnProperty.call(analysisSwitches, key) || typeof args.toggle !== "boolean")
            {
              throw new Error("Unknown Analysis preference request");
            }
            if (args.toggle) { analysisSwitches[key] = !analysisSwitches[key]; }
            return analysisSwitches[key];
          }
          if (command === "toggle_wire_ids") { wireIds = !wireIds; return wireIds; }
          if (command === "select_editor_language" && args.command === "mnNative") { language = "English"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.zh-Hans") { language = "Chinese, Simplified"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.zh-Hant") { language = "Chinese, Traditional"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.fr") { language = "French"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.de") { language = "German"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.hu") { language = "Hungarian"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.ja") { language = "Japanese"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.pt") { language = "Portuguese"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.ru") { language = "Russian"; return language; }
          if (command === "select_editor_language" && args.command === "mnLanguage.es") { language = "Spanish"; return language; }
          if (command === "select_normal_view") { pageLayout = false; return pageLayout; }
          if (command === "select_schematic_view")
          {
            if (viewWriteError) { viewWriteError = false; throw new Error("Could not save 2D View: access denied"); }
            return null;
          }
          if (command === "select_page_layout_view") { pageLayout = true; return pageLayout; }
          if (command === "save_document")
          {
            state.modified = false;
            return structuredClone(state);
          }
          if (command === "analysis_status")
          {
            return { sources: [], canRepeat: transientResult !== null, result: transientResult, helpAvailable: false,
              nativeTransient: acceptedTransient ? { type: "ready", settings: acceptedTransient } : nativeTransient };
          }
          if (command === "analysis_run")
          {
            if (nativeDc === "unsupported") { throw new Error("Saved native analysis mode Parameter stepping requires a multiple-case analysis."); }
            const request = args.request as { type: string; settings?: TransientSettings };
            if (nativeTransient?.type === "ready" && (request.type === "transient" || request.type === "repeat"))
            {
              const settings = request.type === "repeat" ? acceptedTransient : request.settings;
              if (!settings) { throw new Error("No previous simulation request is available"); }
              if (settings.endDisplay === "0") { throw new Error("End display must be greater than Start display"); }
              if (JSON.stringify(settings) !== JSON.stringify(acceptedTransient ?? nativeTransient.settings)) { state.modified = true; }
              acceptedTransient = settings;
              transientRun += 1;
              transientResult = {
                id: `native-transient-${transientRun}`,
                title: "Transient Analysis",
                engine: "Built-in solver",
                summary: "1 curve over 3 points",
                domain: "time",
                table: settings.drawExcitation
                  ? { columns: ["time", "V(2)", "Excitation V(VG1)"], rows: [[0, 0, 0], [1e-6, 0.63, 1], [30e-6, 1, 1]] }
                  : { columns: ["time", "V(2)"], rows: [[0, 0], [1e-6, 0.63], [30e-6, 1]] },
              };
              return transientResult;
            }
            return { title: "DC operating point", engine: "Built-in solver", summary: "1 curve at 1 point", table: { columns: ["V(2)"], rows: [[nativeDc ? 8 : 5]] } };
          }
          if (command === "edit")
          {
            const edit = args.edit as { type: string; kind: string; at: { x: number; y: number }; id: number; value: string };
            if (edit.type === "place")
            {
              state.parts.push({ ...state.parts[0], id: state.parts.length + 1, label: `${edit.kind}3`, kind: edit.kind, at: edit.at });
              state.modified = true; state.canUndo = true;
            }
            if (edit.type === "select") { state.selected = edit.id ? [edit.id] : []; }
            if (edit.type === "selectAll") { state.selected = state.parts.map((part) => part.id); }
            if (edit.type === "copy") { state.canPaste = true; }
            if (edit.type === "value") { const part = state.parts.find((part) => part.id === edit.id); if (part) { part.value = edit.value; } }
          }
          if (command === "operating_point") { return "DC operating point\nV(2) 5.000000"; }
          if (command === "netlist") { return "Test circuit\nR1 1 2 1k\n.END\n"; }
          return structuredClone(state);
        },
      },
    });
  }, options);
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(2);
}

test("2D View is editor-wide, remains selected after a write failure and never changes the circuit or camera", async ({ page }) =>
{
  await mockNative(page, { pageLayout: true, viewWriteError: true });
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await page.getByRole("button", { name: /Resistor/ }).click();
  await sheet.click({ position: { x: 510, y: 180 } });
  await page.keyboard.press("Escape");
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await page.locator('[data-part-id="3"]').click();
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await expect(sheet).toHaveAttribute("data-zoom", "1.25");
  const world = page.getByTestId("world");
  const camera = await world.getAttribute("transform");
  const calls = () => page.evaluate(() => (window as unknown as {
    __testCalls: { command: string; args: Record<string, unknown> }[];
  }).__testCalls.filter(call => ["edit", "save_document", "select_schematic_view"].includes(call.command)));
  const before = await calls();
  for (let attempt = 0; attempt < 3; attempt++)
  {
    await viewGroup(page, "editor");
    const item = page.locator('[data-command-id="mn2DView"]');
    await expect(item).toHaveAttribute("aria-checked", "true");
    await expect(page.locator('[data-command-id="mn3DView"]')).toHaveCount(0);
    await expect(page.locator('[data-command-id="mnPageLayoutView"]')).toHaveAttribute("aria-checked", "true");
    if (attempt === 2 && process.env.TIARA_TEXT_SCREENSHOTS)
    {
      await item.hover();
      await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/view-2d.png" });
    }
    await item.click();
    if (attempt === 0) { await expect(page.getByRole("alert")).toContainText("Could not save 2D View"); }
    else { await expect(page.getByRole("alert")).toHaveCount(0); }
    await expect(page.locator('[data-part-id="3"]')).toHaveClass(/selected/);
    await expect(page.getByLabel("Unsaved changes")).toBeVisible();
    expect(await world.getAttribute("transform")).toEqual(camera);
  }
  expect((await calls()).slice(before.length)).toEqual(Array(3).fill({ command: "select_schematic_view", args: { command: "mn2DView" } }));
});

test("Normal View selects the persisted radio value without changing zoom or editing the circuit", async ({ page }) =>
{
  await mockNative(page, { pageLayout: true });
  const canvas = page.locator(".schematic");
  const zoom = await canvas.getAttribute("data-zoom");
  for (let repeat = 0; repeat < 2; repeat++)
  {
    await viewGroup(page, "editor");
    const normal = page.locator('[data-command-id="mnNormalView"]');
    await expect(normal).toHaveAttribute("aria-checked", repeat ? "true" : "false");
    await normal.click();
  }
  await viewGroup(page, "editor");
  await expect(page.locator('[data-command-id="mnNormalView"]')).toHaveAttribute("aria-checked", "true");
  expect(await canvas.getAttribute("data-zoom")).toBe(zoom);
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "select_normal_view")).toHaveLength(2);
  expect(calls.filter((call) => call.command === "edit")).toHaveLength(0);
});

test("Page Layout View and Normal View remain mutually exclusive on repeated choices", async ({ page }) =>
{
  await mockNative(page);
  for (const [command, selected] of [["mnPageLayoutView", true], ["mnPageLayoutView", true], ["mnNormalView", false], ["mnNormalView", false]] as const)
  {
    await viewGroup(page, "editor");
    await page.locator(`[data-command-id="${command}"]`).click();
    await viewGroup(page, "editor");
    await expect(page.locator('[data-command-id="mnPageLayoutView"]')).toHaveAttribute("aria-checked", String(selected));
    await expect(page.locator('[data-command-id="mnNormalView"]')).toHaveAttribute("aria-checked", String(!selected));
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
  }
});

test("reference clipboard commands and shortcuts share native selection state", async ({ page }) =>
{
  await mockNative(page);
  const edit = page.getByRole("menuitem", { name: "Edit", exact: true });
  await edit.click();
  await expect(page.locator('[data-command-id="Copy"]')).toBeDisabled();
  await expect(page.locator('[data-command-id="Paste"]')).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+a");
  await expect(page.locator(".part.selected")).toHaveCount(2);
  await edit.click(); await page.locator('[data-command-id="Copy"]').click();
  await edit.click(); await expect(page.locator('[data-command-id="Paste"]')).toBeEnabled();
  await page.keyboard.press("Control+v");
  await page.keyboard.press("Escape");
  await edit.click(); await page.locator('[data-command-id="mnRotateLeft"]').click();
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: { edit?: Edit } }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "edit").map((call) => call.args.edit?.type)).toEqual(["selectAll", "copy", "paste", "rotateLeft"]);
});

test("Save and Save As keep distinct routes from menus and shortcuts", async ({ page }) =>
{
  await mockNative(page);
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+s"); await page.keyboard.press("Control+Shift+s");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Save"]').click();
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="SaveAs"]').click();
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: unknown }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "save_document").map((call) => call.args)).toEqual([
    { saveAs: false }, { saveAs: true }, { saveAs: false }, { saveAs: true },
  ]);
});

test("zoom keeps the anchor fixed and grid snapping uses the same transform", () =>
{
  const camera = { x: 37, y: -25, scale: 0.7 };
  const anchor = { x: 180, y: 260 };
  const before = worldPoint(anchor, camera);
  const after = worldPoint(anchor, zoomAt(camera, 2.5, anchor));
  expect(after.x).toBeCloseTo(before.x, 10);
  expect(after.y).toBeCloseTo(before.y, 10);
  expect(snap({ x: 4.48, y: -1.8 })).toEqual({ x: 4, y: -2 });
  expect(zoomAt(camera, 1000, anchor).scale).toBe(4);
  expect(zoomAt(camera, 0.0001, anchor).scale).toBe(0.25);
  expect(fitCamera(emptySnapshot, 600, 400).scale).toBe(1);
});

for (const viewport of [{ width: 1440, height: 960 }, { width: 900, height: 620 }])
{
  test(`grid fills the available viewport at ${viewport.width}×${viewport.height}`, async ({ page }) =>
  {
    await page.setViewportSize(viewport);
    await mockNative(page);
    for (const light of [false, true])
    {
      if (light) { await page.getByRole("button", { name: "Toggle theme" }).click(); }
      const bounds = await page.locator(".schematic").boundingBox();
      expect(bounds).toBeTruthy();
      const fill = await page.locator(".grid-fill").boundingBox();
      expect(fill?.width).toBeCloseTo(bounds!.width, 1);
      expect(fill?.height).toBeCloseTo(bounds!.height, 1);
      expect(bounds!.height).toBeGreaterThan(180);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(viewport.width);
      const toolbar = page.getByRole("toolbar", { name: "Editor toolbar" });
      await expect(toolbar.getByRole("button", { name: "Run DC", exact: true })).toBeInViewport({ ratio: 0.99 });
      await expect(toolbar.getByRole("menubar", { name: "Interactive mode selector" })).toBeInViewport({ ratio: 0.99 });
      expect(await toolbar.evaluate(bar => bar.scrollWidth <= bar.clientWidth && bar.scrollHeight <= bar.clientHeight)).toBe(true);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width);
    }
    const before = (await page.locator(".schematic").boundingBox())!.width;
    await page.getByRole("button", { name: "Component library", exact: true }).click();
    expect((await page.locator(".schematic").boundingBox())!.width).toBeGreaterThan(before);
    await expect(page.locator(".grid-fill")).toHaveAttribute("width", "100%");
  });
}

test("placed symbols have SVG bodies, pins and upright labels", async ({ page }) =>
{
  await mockNative(page);
  const resistor = page.locator('[data-part-id="1"]');
  await expect(resistor.locator("[data-symbol-body]")).toHaveCount(1);
  expect(await resistor.locator("[data-symbol-body]").evaluate((element) => (element as SVGGraphicsElement).getBBox().width)).toBeGreaterThan(60);
  await expect(resistor.locator(".pin")).toHaveCount(2);
  await expect(resistor.locator(".part-label")).toHaveText("R1");
  await expect(page.locator('[data-part-id="2"] [data-part-geometry]')).toHaveAttribute("transform", "rotate(90) scale(1 1)");
});

test("showing new analysis results preserves the saved results-panel preference", async ({ page }) =>
{
  await mockNative(page);
  const results = page.getByRole("button", { name: "Results panel", exact: true });
  await results.click();
  await expect(results).toHaveAttribute("aria-pressed", "false");
  await page.getByRole("button", { name: "Run DC", exact: true }).click();
  await expect(results).toHaveAttribute("aria-pressed", "true");
  await page.reload();
  await expect(results).toHaveAttribute("aria-pressed", "false");
});

test("root clicks, outside presses and Escape dismiss menus without editing", async ({ page }) =>
{
  await mockNative(page);
  const file = page.getByRole("menuitem", { name: "File", exact: true });
  await file.click(); await expect(page.getByRole("menu", { name: "File", exact: true })).toBeVisible();
  await file.click(); await expect(page.getByRole("menu")).toHaveCount(0);
  await page.getByRole("button", { name: /Resistor/ }).click();
  await file.click();
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 300, y: 200 } });
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(page.locator("[data-part-id]")).toHaveCount(2);
  await file.click();
  await page.getByRole("button", { name: "Run DC", exact: true }).click();
  const solverCalls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string }[] }).__testCalls.filter((call) => call.command === "analysis_run").length);
  expect(solverCalls).toBe(0);
  await file.click(); await page.keyboard.press("Escape"); await expect(page.getByRole("menu")).toHaveCount(0);
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 300, y: 200 } });
  await expect(page.locator("[data-part-id]")).toHaveCount(3);
});

test("menu keyboard navigation skips disabled actions and hover switches roots", async ({ page }) =>
{
  await mockNative(page);
  const file = page.getByRole("menuitem", { name: "File", exact: true });
  await file.focus(); await page.keyboard.press("ArrowDown");
  await expect(page.locator('[data-command-id="mnNew"]')).toBeFocused();
  await page.keyboard.press("ArrowRight"); await page.keyboard.press("ArrowDown");
  // All Edit commands are disabled before any selection or edit.
  await expect(page.getByRole("menu", { name: "Edit", exact: true })).toBeVisible();
  await page.getByRole("menuitem", { name: "View", exact: true }).hover();
  await expect(page.getByRole("menu", { name: "View", exact: true })).toBeVisible();
  await page.keyboard.press("Escape"); await expect(page.getByRole("menu")).toHaveCount(0);
});

test("zoom changes geometry and placement resolves to the snapped world coordinate", async ({ page }) =>
{
  await mockNative(page);
  const errors: string[] = [];
  page.on("console", (message) => { if (message.type() === "error") { errors.push(message.text()); } });
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await expect(sheet).toHaveAttribute("data-zoom", "1.25");
  await expect(page.getByTestId("world")).toHaveAttribute("transform", /scale\(1.25\)/);
  await sheet.hover({ position: { x: 240, y: 180 } }); await page.mouse.wheel(0, -120);
  await expect.poll(async () => Number(await sheet.getAttribute("data-zoom"))).toBeGreaterThan(1.25);
  const scale = Number(await sheet.getAttribute("data-zoom"));
  const x = Number(await sheet.getAttribute("data-camera-x"));
  const y = Number(await sheet.getAttribute("data-camera-y"));
  await page.getByRole("button", { name: /Resistor/ }).click();
  await sheet.click({ position: { x: 240, y: 180 } });
  await expect(page.locator("[data-part-id]")).toHaveCount(3);
  await expect(page.locator('[data-part-id="3"]')).toHaveAttribute("transform", `translate(${Math.round((240 - x) / scale / GRID) * GRID} ${Math.round((180 - y) / scale / GRID) * GRID})`);
  expect(errors).toEqual([]);
});

test("pan, fit and resizing change the real viewport", async ({ page }) =>
{
  await mockNative(page);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const box = (await sheet.boundingBox())!;
  const before = Number(await sheet.getAttribute("data-camera-x"));
  await page.mouse.move(box.x + 220, box.y + 160); await page.mouse.down({ button: "middle" });
  await page.mouse.move(box.x + 280, box.y + 200); await page.mouse.up({ button: "middle" });
  await expect(sheet).toHaveAttribute("data-camera-x", String(before + 60));
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  expect(Number(await sheet.getAttribute("data-zoom"))).toBeGreaterThan(0.25);
  const separator = page.getByRole("separator", { name: "Resize left panel" });
  await separator.focus(); await page.keyboard.press("ArrowRight");
  await expect(separator).toHaveAttribute("aria-valuenow", "234");
});

test("selection edits values through IPC and results use the Rust command boundary", async ({ page }) =>
{
  await mockNative(page);
  await page.locator('[data-part-id="1"] [data-symbol-body]').click({ force: true });
  await page.getByRole("textbox", { name: "Component value" }).fill("2k");
  await page.getByRole("textbox", { name: "Component value" }).press("Enter");
  await expect(page.locator('[data-part-id="1"] .part-value')).toHaveText("2k");
  await page.getByRole("button", { name: "Run DC", exact: true }).click();
  await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText("5.000000");
  await page.getByRole("tab", { name: "Netlist", exact: true }).click();
  await expect(page.getByRole("tabpanel", { name: "Netlist" })).toContainText(".END");
});

test("browser preview is honest about its read-only boundary", async ({ page }) =>
{
  await page.goto("/");
  await expect(page.getByText("Layout preview", { exact: false })).toBeVisible();
  await expect(page.getByRole("button", { name: /Resistor/ })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeDisabled();
  await page.getByRole("button", { name: "Toggle theme" }).click();
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme", "light");
});

test("the configured development CSP permits the Vite React startup", async ({ page }) =>
{
  await page.route("http://127.0.0.1:1420/", async (route) =>
  {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.devCsp } });
  });
  await page.goto("/");
  await expect(page.locator(".workbench")).toBeVisible();
  await expect(page.getByRole("button", { name: "Toggle theme" })).toBeEnabled();
  expect(tauriConfig.app.security.csp).not.toContain("script-src 'self' 'unsafe-inline'");
});

test("the production frontend starts under the packaged CSP", async ({ page }) =>
{
  await page.route("http://127.0.0.1:1422/", async (route) =>
  {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.csp } });
  });
  await page.goto("http://127.0.0.1:1422/");
  await expect(page.locator(".workbench")).toBeVisible();
  await page.getByRole("button", { name: "Toggle theme" }).click();
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme", "light");
});
