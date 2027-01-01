import type { NetlistSelection } from "./types.ts";
import { NetlistFocus, NetlistInputCommand as Command, netlist_input, netlist_selection, netlist_shortcut } from "../wasm.ts";

export function textareaText(source: string): string {
  return source.replace(/\r\n?/g, "\n");
}

export function offsets([start, end]: Uint32Array): NetlistSelection {
  return { start, end };
}

function position(value: number) {
  return Number.isFinite(value) ? Math.min(0xffffffff, Math.max(0, value)) : 0;
}

function range(source: string, selection: NetlistSelection, toSource: boolean) {
  return offsets(netlist_selection(source, position(selection.start), position(selection.end), toSource));
}

export const sourceSelection = (source: string, selection: NetlistSelection) => range(source, selection, true);
export const textareaSelection = (source: string, selection: NetlistSelection) => range(source, selection, false);

type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey"> & { isComposing?: boolean };
const fields = { source: NetlistFocus.Source, otherEditable: NetlistFocus.OtherEditable, menu: NetlistFocus.Menu };
type Focus = keyof typeof fields;

export function shortcut(event: Key, focus: Focus = "menu", selected = false) {
  return netlist_shortcut(event as KeyboardEvent, fields[focus], selected);
}

function history(command: Command | undefined) {
  if (command === Command.Undo) return "undo" as const;
  if (command === Command.BlockRedo) return "blocked" as const;
  return null;
}

export const historyInput = (type: string) => history(netlist_input(type));
export const historyShortcut = (event: Key) => history(shortcut(event));
export const cutInput = (type: string) => netlist_input(type) === Command.Cut;
export const pasteInput = (type: string) => netlist_input(type) === Command.Paste;
export const cutShortcut = (event: Key) => shortcut(event) === Command.Cut;
export const copyShortcut = (event: Key) => shortcut(event) === Command.Copy;
export const findShortcut = (event: Key) => shortcut(event) === Command.Find;
export const searchAgainShortcut = (event: Key) => shortcut(event) === Command.SearchAgain;
export const replaceShortcut = (event: Key) => shortcut(event) === Command.Replace;
export const helpShortcut = (event: Key) => shortcut(event) === Command.Help;
export const closeShortcut = (event: Key) => shortcut(event) === Command.Close;
export const printShortcut = (event: Key) => shortcut(event) === Command.Print;
export const selectAllShortcut = (event: Key, focus: Focus) => shortcut(event, focus) === Command.SelectAll;
export const deleteShortcut = (event: Key, focus: Focus, selected: boolean) => shortcut(event, focus, selected) === Command.Delete;

export function pasteKeyAction(event: Key, focus: Focus) {
  if (shortcut(event) !== Command.Paste) return null;
  return shortcut(event, focus) === Command.Paste ? "paste" : "forward";
}
