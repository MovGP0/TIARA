import { WorkbenchMenus } from "./wasm.ts";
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

const catalog = new WorkbenchMenus(JSON.stringify(reference.runtimeMenu));

function query(state: MenuState, actions: MenuActions, extra?: string[]) {
  const commands = Object.fromEntries(Object.entries(actions).map(([id, action]) => [id, {
    run: typeof action.run === "function", disabled: !!action.disabled, hidden: !!action.hidden,
    checked: action.checked == null ? undefined : !!action.checked, reason: action.reason,
  }]));
  return JSON.stringify({ state, actions: commands, extra });
}

export function referenceEntries(state: MenuState = initialState): ReferenceEntry[] {
  return JSON.parse(catalog.entries(JSON.stringify(state)));
}

type Shortcut = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;
export function referenceShortcut(event: Shortcut, state: MenuState = initialState, actions: MenuActions = {}) {
  return catalog.shortcut(JSON.stringify({
    state, key: event.key.toLowerCase(), control: event.ctrlKey || event.metaKey,
    alt: event.altKey, shift: event.shiftKey, hidden: Object.keys(actions).filter(id => actions[id].hidden),
  }));
}

export function referenceMenus(actions: MenuActions, extra: Record<string, MenuItem[]> = {}, state: MenuState = initialState): Menu[] {
  const menus: Menu[] = JSON.parse(catalog.menus(query(state, actions, Object.keys(extra).filter(id => extra[id].length))));
  function bind(items: (MenuItem | { append: string })[]): MenuItem[] {
    return items.flatMap(item => {
      if ("append" in item) return extra[item.append];
      if (item.children) item.children = bind(item.children);
      if (item.id && !item.separator) item.run = actions[item.id]?.run;
      return item;
    });
  }
  for (const menu of menus) menu.items = bind(menu.items);
  return menus;
}

export function menuCoverage(actions: MenuActions, state: MenuState = initialState): {
  id: string; path: string[]; visible: boolean; state: "submenu" | "connected" | "pending" | "referenceUnavailable";
}[] {
  return JSON.parse(catalog.coverage(query(state, actions)));
}
