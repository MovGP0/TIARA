import type { NetlistSelection } from "./types.ts";

const encoder = new TextEncoder();

export function textareaText(source: string): string
{
  return source.replace(/\r\n?/g, "\n");
}

/** Textareas normalize CRLF and CR to LF and count UTF-16 code units. */
function boundaries(source: string): { bytes: number; dom: number }[]
{
  const result = [{ bytes: 0, dom: 0 }];
  let bytes = 0; let dom = 0;
  for (let index = 0; index < source.length;)
  {
    const point = source.codePointAt(index);
    if (point === undefined) { break; }
    const part = source[index] === "\r" && source[index + 1] === "\n" ? "\r\n" : String.fromCodePoint(point);
    bytes += encoder.encode(part).length;
    dom += part === "\r\n" ? 1 : part.length;
    result.push({ bytes, dom });
    index += part.length;
  }
  return result;
}

function range(source: string, selection: NetlistSelection, from: "bytes" | "dom", to: "bytes" | "dom"): NetlistSelection
{
  const points = boundaries(source);
  const offset = (value: number) =>
  {
    const limit = Number.isFinite(value) ? Math.max(0, Math.trunc(value)) : 0;
    let mapped = 0;
    for (const point of points)
    {
      if (point[from] > limit) { break; }
      mapped = point[to];
    }
    return mapped;
  };
  const start = offset(selection.start);
  return { start, end: Math.max(start, offset(selection.end)) };
}

export function sourceSelection(source: string, selection: NetlistSelection): NetlistSelection
{
  return range(source, selection, "dom", "bytes");
}

export function textareaSelection(source: string, selection: NetlistSelection): NetlistSelection
{
  return range(source, selection, "bytes", "dom");
}

/** Native history must not edit the textarea independently of core history. */
export function historyInput(inputType: string): "undo" | "blocked" | null
{
  return inputType === "historyUndo" ? "undo" : inputType === "historyRedo" ? "blocked" : null;
}

export function historyShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): "undo" | "blocked" | null
{
  const key = event.key.toLowerCase();
  if (!(event.ctrlKey || event.metaKey) || event.altKey || !["z", "y"].includes(key)) { return null; }
  return key === "z" && !event.shiftKey ? "undo" : "blocked";
}

export function cutShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "x";
}

export function copyShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "c";
}

export function cutInput(inputType: string): boolean
{
  return inputType === "deleteByCut";
}

export function pasteKeyAction(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }, focus: "source" | "otherEditable" | "menu"): "paste" | "forward" | null
{
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== "v") { return null; }
  return focus === "otherEditable" ? "forward" : "paste";
}

export function pasteInput(inputType: string): boolean
{
  return inputType === "insertFromPaste" || inputType === "insertFromPasteAsQuotation";
}

/** Ctrl+Delete is the recovered menu shortcut; plain Delete uses it for a selection. */
export function deleteShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }, focus: "source" | "otherEditable" | "menu", selected: boolean): boolean
{
  return selected && !event.isComposing && event.key === "Delete" && !event.altKey && !event.shiftKey
    && focus !== "otherEditable" && (focus === "source" || event.ctrlKey || event.metaKey);
}

export function selectAllShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }, focus: "source" | "otherEditable" | "menu"): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !event.isComposing
    && event.key.toLowerCase() === "a" && focus !== "otherEditable";
}

export function findShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !event.isComposing && event.key.toLowerCase() === "f";
}

export function searchAgainShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return event.key === "F3" && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !event.isComposing;
}

export function replaceShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !event.isComposing && event.key.toLowerCase() === "r";
}

export function helpShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return event.key === "F1" && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !event.isComposing;
}

export function closeShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return event.key === "F4" && event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !event.isComposing;
}

export function printShortcut(event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean; isComposing?: boolean }): boolean
{
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && !event.isComposing && event.key.toLowerCase() === "p";
}
