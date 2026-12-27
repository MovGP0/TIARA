import { expect, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptyAnalysis } from "../../src/analysis";
import type { HardwareAction, HardwareInfo, MeasurementAction, MeasurementReply } from "../../src/measurement-options/types";
import { emptySnapshot, type Snapshot } from "../../src/types";
import { mockTauri } from "./tauri";

export const noHardware = "No hardware setup provider is available.";
export const native = "Generator matching is unavailable for native TSC files.";
export const nested = "Generator matching can only be changed on the top-level sheet.";
export const disabled = "Hardware is disabled. Enable it and press OK before opening setup.";

export async function capture(subject: Locator, name: string)
{
  const directory = process.env.TIARA_TM_SCREENSHOTS;
  if (directory) { await subject.screenshot({ path: join(directory, name + ".png") }); }
}

interface Driver
{
  setup(owner: string): HardwareInfo;
  command(action: HardwareAction): Promise<HardwareInfo>;
  release(): void;
}

export async function fixture(page: Page, provider: boolean | Driver = false)
{
  const documents = ["Receiver.tsm", "Filter.tsm", "Legacy.tsc", "Stage.tsm"].map((name, i) =>
    ({ name, id: String(i + 1), modified: false, matching: false }));
  let active = documents[0];
  const owner = () => active.id + (active.id === "4" ? ":[7]" : ":[]");
  const snapshot = (): Snapshot => ({
    ...emptySnapshot, documentId: active.id, name: active.name, interactiveOwner: owner(),
    format: active.id === "3" ? "tsc" : "tsm", macroDepth: active.id === "4" ? 1 : 0,
    modified: active.modified, canUndo: active.modified,
    documents: documents.map(({ name, id, modified }) => ({ name, id, modified })),
  });
  const calls: MeasurementAction[] = [];
  const host = { disableHardware: false, error: "", wrongOwner: false, wrongDocument: false, hold: Promise.resolve() };
  const driver = typeof provider === "object" ? provider : undefined;
  await page.exposeFunction("hardware", (action: HardwareAction) =>
  {
    if (!driver || host.disableHardware || action.owner !== owner()) { throw new Error("Hardware request outside its owner"); }
    return driver.command(action);
  });
  await page.exposeFunction("measurement", async (action: MeasurementAction): Promise<MeasurementReply> =>
  {
    calls.push(action);
    if (action.owner !== owner()) { throw new Error("The active circuit or scope changed. Reopen T&M Options."); }
    const sheet = active;
    const matchingUnavailable = active.id === "3" ? native : active.id === "4" ? nested : null;
    let document = null;
    await host.hold;
    if (host.error) { throw new Error(host.error); }
    if (action.type === "apply")
    {
      if (action.expected.generatorMatching !== active.matching || action.expected.disableHardware !== host.disableHardware)
      { throw new Error("Measurement options changed. Reopen T&M Options."); }
      if (active.matching !== action.generatorMatching)
      {
        if (matchingUnavailable) { throw new Error(matchingUnavailable); }
        active.matching = action.generatorMatching;
        active.modified = true;
        document = snapshot();
        if (host.wrongDocument) { document.interactiveOwner = "99:[]"; document.name = "Wrong.tsm"; }
      }
      host.disableHardware = action.disableHardware;
      if (host.disableHardware) { driver?.release(); }
    }
    const setupUnavailable = !provider ? noHardware : host.disableHardware ? disabled : null;
    if (action.type === "setup" && setupUnavailable) { throw new Error(setupUnavailable); }
    return { owner: host.wrongOwner ? "99:[]" : action.owner, document, matchingUnavailable, setupUnavailable,
      generatorMatching: sheet.matching, disableHardware: host.disableHardware,
      hardware: action.type === "setup" ? driver?.setup(action.owner) : undefined };
  });
  await page.exposeFunction("sheet", (id?: string) =>
  {
    if (id && id !== active.id)
    {
      driver?.release();
      active = documents.find(doc => doc.id === id)!;
    }
    return snapshot();
  });
  await mockTauri(page, analysis =>
  {
    const host = window as unknown as {
      hardware: (action: unknown) => Promise<unknown>;
      measurement: (action: unknown) => Promise<unknown>;
      sheet: (id?: string) => Promise<{ interactiveOwner: string }>;
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "measurement_hardware": return host.hardware(args.action);
        case "measurement_options": return host.measurement(args.action);
        case "activate_document": return host.sheet(String(args.id));
        case "analysis_status": return analysis;
        case "interactive_status": return { owner: (await host.sheet()).interactiveOwner, epoch: "1",
          mode: "dc", running: false, busy: false, analysis };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        default: return host.sheet();
      }
    } } });
  }, emptyAnalysis);
  await page.goto("/");
  const dialog = page.getByRole("dialog", { name: "T&M Options", exact: true });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const matching = dialog.getByRole("checkbox", { name: "Generator matching", exact: true });
  const hardware = dialog.getByRole("checkbox", { name: "Disable Hardware", exact: true });
  const setup = button("HW Setup...");
  const ok = button("OK");
  const cancel = button("Cancel");
  const alert = dialog.getByRole("alert");
  const tab = (name: string) => page.getByRole("tab", { name });
  const switchTo = async (name: string) =>
  {
    await tab(name).click();
    await expect(tab(name)).toHaveAttribute("aria-selected", "true");
  };
  const open = async (screenshot = false) =>
  {
    await page.locator('[data-command-id="mnTM"]').click();
    const menu = page.getByRole("menu", { name: "T&M", exact: true });
    const item = menu.getByRole("menuitem", { name: "Options...", exact: true });
    await expect(item).toHaveAttribute("data-command-id", "MeasOptions");
    await expect(item.locator("kbd")).toBeEmpty();
    if (screenshot)
    {
      await item.hover();
      await capture(menu, "options-menu");
    }
    await item.press("Enter");
    await expect(dialog).toBeVisible();
  };
  return { host, calls, open, dialog, button, matching, hardware, setup, ok, cancel, alert, tab, switchTo };
}
