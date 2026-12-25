import type { Page } from "@playwright/test";
import { emptySnapshot } from "../../src/types";
import type { Snapshot } from "../../src/types";
import { emptyAnalysis } from "../../src/analysis";
import type { Action, Status } from "../../src/instruments/types";
import type { Controls, PreferenceAction } from "../../src/instruments/preferenceTypes";
import { mockTauri } from "./tauri";

// Supply only command transport and document state. Each instrument test
// owns the source, analytical response and supported actions.
export async function bench<D extends keyof Controls>(page: Page, defaults: Pick<Controls, D>,
  apply: (action: Action, status: Status) => string | null, draft?: Partial<Snapshot>)
{
  const saved = new Map<D, { revision: number; settings: Controls[D] }>();
  const calls: Action[] = [];
  const status: Status = { owner: "Test:[]", devices: [], session: null, revision: "0", lastPs: null,
    ready: false, mode: null, ports: ["voltage", "logic"], maxFrames: 2000, maxReadings: 8000 };
  await page.exposeFunction("preferences", (action: PreferenceAction<D>) =>
  {
    const { slot, device } = action.key;
    const entry = saved.get(device) ?? { revision: 0, settings: defaults[device] };
    if (action.type === "save")
    {
      if (action.revision !== entry.revision) { throw new Error("Stale settings"); }
      entry.revision++;
      entry.settings = action.profile.settings;
      saved.set(device, entry);
    }
    return { version: 1, slot, revision: entry.revision, profile: { device, settings: entry.settings } };
  });
  await page.exposeFunction("instrument", (action: Action) =>
  {
    calls.push(action);
    if ("target" in action && (action.target.session !== status.session || action.target.revision !== status.revision))
    {
      throw new Error("Stale target");
    }
    let added = null;
    switch (action.type)
    {
      case "status": break;
      case "start":
        status.ready = true;
        status.mode = action.mode;
        status.session = "Test/" + status.revision;
        break;
      case "stop": status.ready = false; status.session = null; status.devices = []; break;
      case "remove": status.devices = status.devices.filter(item => item.instance !== action.instance); break;
      default: added = apply(action, status); break;
    }
    if (action.type !== "status" && action.type !== "acquire") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status, added };
  });
  await mockTauri(page, ({ empty, analysis, draft }) =>
  {
    const parts = [1, 2, 3].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "R",
      label: "R" + id, value: "10", at: { x: 8 + (id - 1) * 12, y: 12 }, pins: [{ name: "1", offset: { x: 0, y: -2 } }],
    }));
    const documents = ["Test", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "Test", interactiveOwner: "Test:[]", parts, documents, ...draft };
    const ports = window as unknown as { instrument: (a: unknown) => unknown; preferences: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "edit":
        {
          const edit = args.edit as { type: string; id: number };
          if (edit.type === "select") { sheet.selected = edit.id == null ? [] : [edit.id]; }
          break;
        }
        case "instrument_preferences": return ports.preferences(args.action);
        case "instrument_action": return ports.instrument(args.action);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, draft });
  await page.goto("/");
  async function launch(...commands: string[])
  {
    await page.mouse.move(0, 0);
    for (const id of ["mnTM", ...commands]) { await page.locator('[data-command-id="' + id + '"]').press("Enter"); }
  }
  return { calls, saved, launch };
}
