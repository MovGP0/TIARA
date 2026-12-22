import type { Menu } from "../MenuBar";

// SchematicEditor.PopupInteract: each popup entry shares its main-menu handler.
const choices = [
  ["pmIntDC", "mnIntDC"],
  ["pmIntAC", "mnIntAC"],
  ["pmIntTransient", "mnIntTransient"],
  ["pmIntTransientSingleShot", "mnIntTransientSingleShot"],
  ["pmIntDigital", "mnIntDigital"],
  ["N25", null],
  ["pmIntOptions", "mnIntOptions"],
] as const;

export function interactiveModeMenu(menus: Menu[]): Menu
{
  const primary = menus.find((menu) => menu.id === "mnInteractive");
  return {
    id: "ToolInteractModeSelect",
    label: "Mode ▾",
    items: choices.map(([id, command]) =>
    {
      if (!command)
      {
        return { id, label: "-", separator: true };
      }
      const item = primary?.items.find((candidate) => candidate.id === command);
      if (!item)
      {
        throw new Error(`Missing Interactive menu command: ${command}`);
      }
      return { ...item, id };
    }),
  };
}
