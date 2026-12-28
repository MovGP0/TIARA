import reference from "./reference/runtime-ui.json" with { type: "json" };
import type { Menu, MenuItem } from "./MenuBar";

export interface ReferenceEntry
{
  id: string;
  label: string;
  visible: boolean;
  enabled: boolean;
  separator: boolean;
  shortcut: string | null;
  accelerator: number | null;
  children: ReferenceEntry[];
  visibilityRule: string;
  referenceUnavailable: boolean;
}
export interface MenuState { insideMacro: boolean; interactiveRunning: boolean }
const initialState: MenuState = { insideMacro: false, interactiveRunning: false };
export type MenuAction = Pick<MenuItem, "run" | "disabled" | "reason" | "checked"> & { hidden?: boolean };
export type MenuActions = Record<string, MenuAction>;

export function enabledMenuCommand(items: MenuItem[], id: string): (() => void) | undefined
{
  for (const item of items)
  {
    if (item.disabled) { continue; }
    if (item.id === id) { return item.run; }
    if (item.children)
    {
      const run = enabledMenuCommand(item.children, id);
      if (run) { return run; }
    }
  }
  return undefined;
}

function allEntries(entries: ReferenceEntry[]): ReferenceEntry[]
{
  return entries.flatMap((entry) => [entry, ...allEntries(entry.children)]);
}
const referenceIds = new Set(allEntries(reference.runtimeMenu).map((entry) => entry.id));

function isVisible(entry: ReferenceEntry, state: MenuState): boolean
{
  switch (entry.visibilityRule)
  {
    case "resource": return entry.visible;
    case "always": return true;
    case "never": return false;
    case "insideMacro": return state.insideMacro;
    case "interactiveRunning": return state.interactiveRunning;
    case "notInteractiveRunning": return !state.interactiveRunning;
    default: throw new Error(`Unsupported reference visibility rule: ${entry.visibilityRule}`);
  }
}

/** Preserve all runtime identities while evaluating the main visibility rules. */
export function referenceEntries(state: MenuState = initialState): ReferenceEntry[]
{
  function resolve(entries: ReferenceEntry[]): ReferenceEntry[]
  {
    return entries.map((entry) => ({ ...entry, visible: isVisible(entry, state), children: resolve(entry.children) }));
  }
  return resolve(reference.runtimeMenu);
}

/** Match visible reference shortcuts with exact modifier state. */
export function referenceShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }, state: MenuState = initialState, actions: MenuActions = {}): string | undefined
{
  function find(entries: ReferenceEntry[]): string | undefined
  {
    for (const entry of entries.filter((item) => item.visible && !actions[item.id]?.hidden && !item.referenceUnavailable))
    {
      if (entry.shortcut)
      {
        const parts = entry.shortcut.toLowerCase().split("+");
        const name = parts.at(-1)!;
        const key = ({ del: "delete", ins: "insert", space: " " } as Record<string, string>)[name] ?? name;
        if (key === event.key.toLowerCase() && parts.includes("ctrl") === (event.ctrlKey || event.metaKey)
          && parts.includes("alt") === event.altKey && parts.includes("shift") === event.shiftKey) { return entry.id; }
      }
      const child = find(entry.children); if (child) { return child; }
    }
    return undefined;
  }
  return find(referenceEntries(state));
}

export function referenceMenus(actions: MenuActions, extra: Record<string, MenuItem[]> = {}, state: MenuState = initialState): Menu[]
{
  for (const id of Object.keys(actions))
  {
    if (!referenceIds.has(id)) { throw new Error(`Unknown reference menu command: ${id}`); }
  }
  function items(parent: ReferenceEntry, root = false): MenuItem[]
  {
    const result = parent.children.filter((entry) => entry.visible && !actions[entry.id]?.hidden).map<MenuItem>((entry) =>
    {
      if (entry.separator) { return { id: entry.id, label: "-", separator: true }; }
      const action = actions[entry.id];
      const children = items(entry);
      return {
        id: entry.id, label: entry.label, accelerator: entry.accelerator ?? undefined,
        shortcut: entry.shortcut ?? undefined, children: children.length ? children : undefined,
        disabled: entry.referenceUnavailable || (children.length ? !entry.enabled || action?.disabled : !action?.run || action.disabled),
        reason: entry.referenceUnavailable ? "This command is not supported." : action?.reason ?? (children.length ? undefined : action ? undefined : "This feature is not available yet."),
        checked: action?.checked, run: action?.run,
      };
    });
    const additions = extra[parent.id];
    if (parent.children.length && additions?.length)
    {
      if (root && result.length) { result.push({ id: `${parent.id}:draft-separator`, label: "-", separator: true }); }
      result.push(...additions);
    }
    return result;
  }
  return referenceEntries(state).filter((entry) => entry.visible && !actions[entry.id]?.hidden).map((entry) => ({
    id: entry.id, label: entry.label, accelerator: entry.accelerator ?? undefined,
    items: items(entry, true),
  }));
}

/** Report presentation separately from functional command migration. */
export function menuCoverage(actions: MenuActions, state: MenuState = initialState)
{
  const entries: { id: string; path: string[]; visible: boolean; state: "submenu" | "connected" | "pending" | "referenceUnavailable" }[] = [];
  function visit(items: ReferenceEntry[], path: string[], visible: boolean)
  {
    for (const item of items)
    {
      if (item.separator) { continue; }
      const current = [...path, item.label];
      const shown = visible && item.visible && !actions[item.id]?.hidden;
      entries.push({ id: item.id, path: current, visible: shown,
        state: item.children.length ? "submenu" : item.referenceUnavailable ? "referenceUnavailable" : actions[item.id]?.run ? "connected" : "pending" });
      visit(item.children, current, shown);
    }
  }
  visit(referenceEntries(state), [], true);
  return entries;
}
