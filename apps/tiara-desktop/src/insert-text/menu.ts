import type { Menu, MenuItem } from "../MenuBar.tsx";
import { memo_menu, memo_shortcut, MemoShortcut } from "../wasm.ts";

type Service = "open" | "saveAs" | "save" | "copy" | "cut" | "paste";
type TextToolsBindings = Partial<Record<Service, { available: () => boolean; run: () => void }>> & {
  available: () => boolean;
  selectAll: () => void;
  settings?: Partial<Record<string, { run: () => void; checked?: boolean; reason?: string }>>;
};

type MenuCommand = "SelectAll" | "Setting" | { Service: Service };
type Row = Omit<MenuItem, "children"> & { id: string; command?: MenuCommand; children?: Row[] };

export function textToolsMenu(bindings: TextToolsBindings): Menu
{
  const { available, settings, selectAll, ...actions } = bindings;
  const active = available();
  const services = Object.fromEntries(Object.entries(actions).map(([name, action]) =>
    [name, action && active && action.available()]));
  const menu: Omit<Menu, "items"> & { items: Row[] } = JSON.parse(memo_menu(JSON.stringify({
    available: active, settings, services,
  })));

  // Menu items can outlive the session that enabled them. Recheck ownership on dispatch.
  function connect({ command, children, ...item }: Row): MenuItem
  {
    if (children) return { ...item, children: children.map(connect) };
    if (!command) return item;
    const setting = settings?.[item.id];
    return { ...item, run: () => {
      if (!bindings.available()) return;
      if (command === "SelectAll") bindings.selectAll();
      else if (command === "Setting") { if (setting && !setting.reason) setting.run(); }
      else {
        const action = bindings[command.Service];
        if (action?.available()) action.run();
      }
    } };
  }
  return { ...menu, items: menu.items.map(connect) };
}

type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;
function shortcut(event: Key)
{
  return memo_shortcut(event.key, event.ctrlKey || event.metaKey, event.altKey, event.shiftKey);
}

export const isTextSelectAll = (event: Key) => shortcut(event) === MemoShortcut.SelectAll;
export const isTextCopy = (event: Key) => shortcut(event) === MemoShortcut.Copy;
export const isTextCut = (event: Key) => shortcut(event) === MemoShortcut.Cut;
export const isTextPaste = (event: Key) => shortcut(event) === MemoShortcut.Paste;

export function textHistoryShortcut(event: Key): "undo" | "redo" | undefined
{
  switch (shortcut(event)) {
    case MemoShortcut.Undo: return "undo";
    case MemoShortcut.Redo: return "redo";
    default: return undefined;
  }
}
