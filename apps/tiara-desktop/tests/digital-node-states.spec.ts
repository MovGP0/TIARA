import { expect, test, type Page } from "@playwright/test";
import { defaultAc, defaultTransient } from "../src/analysis";
import { emptySnapshot, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// View > Active Editor > Show Digital Node States hides and restores
// the sheet levels published by Digital Step-by-Step. The fixture timeline is
// independent of the solver: Input_A rises at 200 µs and Sum follows 42 ns later.
async function openDigitalCircuit(page: Page)
{
  const snapshot: Snapshot = { ...emptySnapshot, format: "tsc", documentId: "digital-states", interactiveOwner: "digital-states:[]",
    parts: [{ id: 20, kind: "R", label: "R1", value: "1k", at: { x: 24, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
  await mockTauri(page, ({ snapshot, transient, transfer }) =>
  {
    const calls: string[] = [];
    Object.assign(window, { digitalStateCalls: calls, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner?: string; changes?: Record<number, { atPs: number; level: string }[]>; startPs?: number; ideal?: boolean } = {}) =>
      {
        calls.push(command);
        if (command === "open_document") { return { ...snapshot, documentId: "other", interactiveOwner: "other:[]" }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false,
          nativeTransient: { type: "ready", settings: transient }, nativeAcTransfer: { type: "ready", settings: transfer } }; }
        if (command === "digital_steps")
        {
          if (args.owner !== snapshot.interactiveOwner) { throw new Error("Wrong schematic owner"); }
          const input = args.changes?.[3] ?? [{ atPs: 200000000, level: "high" }];
          return { nodes: [
            { net: 3, at: { x: 8, y: 8 }, name: "Input_A", input: true, edges: [{ atPs: 0, level: "low" }, ...input] },
            { net: 2, at: { x: 24, y: 8 }, name: "Sum", input: false,
              edges: [{ atPs: 0, level: "low" }, ...input.map((edge) => ({ ...edge, atPs: edge.atPs + (args.ideal ? 0 : 42000) }))] },
          ], nextPs: null };
        }
        return structuredClone(snapshot);
      },
    } });
  }, { snapshot, transient: defaultTransient, transfer: defaultAc });
  await page.goto("/");
  return () => page.evaluate(() => (window as unknown as { digitalStateCalls: string[] }).digitalStateCalls);
}

const anyLevel = (page: Page) => page.getByRole("img", { name: /^(Input_A|Sum) (low|high|high impedance|undefined)$/ });
const toggleItem = (page: Page) => page.locator('[data-command-id="mnShowDigitalNodeStates"]');

async function toggleFromMenu(page: Page, expected: boolean)
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-editor"]').click();
  const item = toggleItem(page);
  await expect(item).toHaveAttribute("role", "menuitemcheckbox");
  await expect(item).toBeEnabled();
  await expect(item).toHaveAttribute("aria-checked", String(expected));
  await item.click();
}

async function startSteps(page: Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByText("Digital Step-by-Step", { exact: true }).click();
  const panel = page.getByRole("region", { name: "Digital Step-by-Step" });
  await expect(panel).toBeVisible();
  return panel;
}

test("Show Digital Node States is checked by default and harmless without a digital session", async ({ page }) =>
{
  const calls = await openDigitalCircuit(page);
  await toggleFromMenu(page, true);
  await expect(anyLevel(page)).toHaveCount(0);
  await toggleFromMenu(page, false);
  await expect(anyLevel(page)).toHaveCount(0);
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-editor"]').click();
  await expect(toggleItem(page)).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  expect(await calls()).not.toContain("digital_steps");
});

test("hiding digital node states keeps stepping and restores the current levels", async ({ page }) =>
{
  const calls = await openDigitalCircuit(page);
  const panel = await startSteps(page);
  const time = panel.getByLabel("Simulation time");
  await expect(page.getByRole("img", { name: "Input_A low", exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Sum low", exact: true })).toBeVisible();

  await toggleFromMenu(page, true);
  await expect(anyLevel(page)).toHaveCount(0);
  await expect(panel).toBeVisible();
  await expect(time).toHaveText("0 s");

  // The simulation continues while hidden: two steps reach the Sum edge.
  const step = panel.getByRole("button", { name: "Step Forward" });
  await step.click();
  await expect(time).toHaveText("200 µs");
  await expect(panel.getByRole("button", { name: "Input_A 1" })).toBeVisible();
  await step.click();
  await expect(time).toHaveText("200042 ns");
  await expect(anyLevel(page)).toHaveCount(0);

  // Restoring shows the levels at the current tick, not those captured when hidden.
  await toggleFromMenu(page, false);
  await expect(page.getByRole("img", { name: "Input_A high", exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Sum high", exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Sum low", exact: true })).toHaveCount(0);
  await expect(time).toHaveText("200042 ns");
  expect((await calls()).filter((command) => command === "digital_steps")).toHaveLength(1);
});

test("changing ideal components restarts step playback and resets manual inputs in the chosen mode", async ({ page }) =>
{
  await openDigitalCircuit(page);
  const panel = await startSteps(page);
  const ideal = panel.getByRole("checkbox", { name: "Ideal components" });
  const step = panel.getByRole("button", { name: "Step Forward" });
  const time = panel.getByLabel("Simulation time");
  const high = page.getByRole("img", { name: "Sum high", exact: true });
  await expect(ideal).not.toBeChecked();
  await panel.getByRole("button", { name: "Input_A 0" }).click();
  await expect(time).toHaveText("1 ps");
  await expect(high).toHaveCount(0);
  await ideal.click();
  await expect(ideal).toBeChecked();
  await expect(time).toHaveText("0 s");
  await step.click();
  await expect(time).toHaveText("200 µs");
  await expect(high).toBeVisible();
  await expect(step).toBeDisabled();
  await panel.getByRole("button", { name: "Reset" }).click();
  await panel.getByRole("button", { name: "Input_A 0" }).click();
  await expect(time).toHaveText("1 ps");
  await expect(high).toBeVisible();
  await ideal.click();
  await expect(ideal).not.toBeChecked();
  await expect(time).toHaveText("0 s");
  await step.click();
  await expect(time).toHaveText("200 µs");
  await expect(high).toHaveCount(0);
  await step.click();
  await expect(time).toHaveText("200042 ns");
  await expect(high).toBeVisible();
});

test("the View menu toggles digital node states from the keyboard", async ({ page }) =>
{
  await openDigitalCircuit(page);
  await startSteps(page);
  const sumLow = page.getByRole("img", { name: "Sum low", exact: true });
  await expect(sumLow).toBeVisible();

  async function focusToggle()
  {
    await page.keyboard.press("Alt+v");
    await expect(page.locator('[data-command-id="view-tools"]')).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await expect(page.locator('[data-command-id="view-editor"]')).toBeFocused();
    await page.keyboard.press("ArrowRight");
    const toggle = toggleItem(page);
    await expect(toggle).toBeVisible();
    const items = page.getByRole("menu", { name: "Active Editor" }).locator("button:enabled");
    await expect(items.first()).toBeFocused();
    for (let i = 0; i < await items.count() && !await toggle.evaluate(item => item.matches(":focus")); i++)
    {
      await page.keyboard.press("ArrowDown");
    }
    await expect(toggle).toBeFocused();
  }
  await focusToggle();
  await expect(toggleItem(page)).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(sumLow).toHaveCount(0);

  await focusToggle();
  await expect(toggleItem(page)).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press(" ");
  await expect(sumLow).toBeVisible();
});

test("restoring digital node states after stopping step-by-step shows no stale levels", async ({ page }) =>
{
  await openDigitalCircuit(page);
  const panel = await startSteps(page);
  await panel.getByRole("button", { name: "Step Forward" }).click();
  await expect(page.getByRole("img", { name: "Input_A high", exact: true })).toBeVisible();
  await toggleFromMenu(page, true);
  await panel.getByRole("button", { name: "Close Digital Step-by-Step" }).click();
  await expect(panel).toHaveCount(0);
  await toggleFromMenu(page, false);
  await expect(anyLevel(page)).toHaveCount(0);

  // Ending the session from the Analysis menu behaves the same way.
  await startSteps(page);
  await toggleFromMenu(page, true);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  const stepMenu = page.locator('[data-command-id="mnDigitalStepbyStep"]');
  await expect(stepMenu).toHaveAttribute("aria-checked", "true");
  await stepMenu.click();
  await expect(panel).toHaveCount(0);
  await toggleFromMenu(page, false);
  await expect(anyLevel(page)).toHaveCount(0);

  // A new session starts from its own initial levels; the hidden preference persists across sessions.
  await toggleFromMenu(page, true);
  const restarted = await startSteps(page);
  await expect(restarted.getByLabel("Simulation time")).toHaveText("0 s");
  await expect(anyLevel(page)).toHaveCount(0);
  await toggleFromMenu(page, false);
  await expect(page.getByRole("img", { name: "Input_A low", exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Input_A high", exact: true })).toHaveCount(0);
});

test("restoring digital node states after switching sheets shows no stale levels", async ({ page }) =>
{
  const calls = await openDigitalCircuit(page);
  const panel = await startSteps(page);
  await toggleFromMenu(page, true);
  await page.keyboard.press("Control+o");
  await expect.poll(calls).toContain("open_document");
  await expect(panel).toHaveCount(0);
  await toggleFromMenu(page, false);
  await expect(anyLevel(page)).toHaveCount(0);
});
