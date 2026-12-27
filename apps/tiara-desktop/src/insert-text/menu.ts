import type { Menu, MenuItem } from "../MenuBar.tsx";
import { textMenuReference } from "./menuReference.ts";
import type { TextMenuReference } from "./menuReference.ts";

interface TextToolsBindings
{
  available: () => boolean;
  selectAll: () => void;
  settings?: Partial<Record<string, { run: () => void; checked?: boolean; reason?: string }>>;
  open?: { available: () => boolean; run: () => void };
  saveAs?: { available: () => boolean; run: () => void };
  save?: { available: () => boolean; run: () => void };
  copy?: { available: () => boolean; run: () => void };
  cut?: { available: () => boolean; run: () => void };
  paste?: { available: () => boolean; run: () => void };
}

function unavailable(entry: TextMenuReference): string
{
  switch (entry.id)
  {
    case "OpenMnu": return "Opening equation text files is not supported yet.";
    case "SaveMnu":
    case "SaveAsMnu": return "Saving equation text files is not supported yet.";
    case "CutMnu": return "Cutting text to the clipboard is not supported yet.";
    case "CopyMnu": return "Copying text to the clipboard is not supported yet.";
    case "PasteMnu": return "Pasting text from the clipboard is not supported yet.";
    case "AutoWrapMnu": return "Wrapping requires an active text editor.";
    case "PopupText":
    case "TransparentMnu":
    case "OpaqueMnu":
    case "NoneMnu":
    case "SolidMnu":
    case "DottedMnu":
    case "Properties1": return "This text session does not provide editable appearance settings.";
    default: throw new Error(`Unknown text popup command: ${entry.id}`);
  }
}

/** Keep the complete recovered popup, with current action ownership. */
export function textToolsMenu(bindings: TextToolsBindings): Menu
{
  function build(entry: TextMenuReference): MenuItem
  {
    const base = { id: entry.id, label: entry.label, accelerator: entry.accelerator, shortcut: entry.shortcut };
    if (entry.separator)
    {
      return { ...base, separator: true };
    }
    if (entry.children)
    {
      return { ...base, disabled: !bindings.available(), children: entry.children.map(build) };
    }
    const setting = bindings.settings?.[entry.id];
    if (setting)
    {
      return { ...base, checked: setting.checked, reason: setting.reason, disabled: !bindings.available() || !!setting.reason,
        run: () => { if (!setting.reason && bindings.available()) { setting.run(); } } };
    }
    if (entry.id === "Selectall1")
    {
      return { ...base, disabled: !bindings.available(), run: () =>
      {
        if (bindings.available())
        {
          bindings.selectAll();
        }
      } };
    }
    if (entry.id === "OpenMnu" && bindings.open)
    {
      return { ...base, disabled: !bindings.available() || !bindings.open.available(),
        reason: "Open requires the file dialog service and an active text entry.", run: () =>
      {
        if (bindings.available() && bindings.open?.available())
        {
          bindings.open.run();
        }
      } };
    }
    const save = entry.id === "SaveMnu" ? bindings.save : entry.id === "SaveAsMnu" ? bindings.saveAs : undefined;
    if (save)
    {
      return { ...base, disabled: !bindings.available() || !save.available(),
        reason: "Saving requires the file dialog service and an active text entry.", run: () =>
      {
        if (bindings.available() && save.available())
        {
          save.run();
        }
      } };
    }
    const clipboard = entry.id === "CopyMnu" ? bindings.copy : entry.id === "CutMnu" ? bindings.cut : entry.id === "PasteMnu" ? bindings.paste : undefined;
    if (clipboard)
    {
      return { ...base, disabled: !bindings.available() || !clipboard.available(),
        reason: `${entry.label} requires the system clipboard service and an active ${entry.id !== "CopyMnu" ? "editable " : ""}text entry.`, run: () =>
      {
        if (bindings.available() && clipboard.available())
        {
          clipboard.run();
        }
      } };
    }
    return { ...base, disabled: true, reason: unavailable(entry) };
  }
  return { id: "TTPopUpBtn", label: "Text tools", items: textMenuReference.map(build) };
}

export function isTextSelectAll(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "a";
}

export function isTextCopy(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "c";
}

export function isTextCut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "x";
}

export function isTextPaste(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "v";
}

export function textHistoryShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): "undo" | "redo" | undefined
{
  if (!(event.ctrlKey || event.metaKey) || event.altKey)
  {
    return undefined;
  }
  const key = event.key.toLowerCase();
  if (key === "z")
  {
    return event.shiftKey ? "redo" : "undo";
  }
  return key === "y" && !event.shiftKey ? "redo" : undefined;
}
