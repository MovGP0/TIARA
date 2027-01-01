import { edit_footprint_record, parse_footprint_record } from "../wasm.ts";

export type Path = (string | number)[];
export type Node = { start: number; end: number; value: string; items?: Node[] };

export function parse(text: string): Node | undefined {
  const tokens = parse_footprint_record(text);
  return tokens === undefined ? undefined : JSON.parse(tokens);
}

// Return the original node so callers can retain its identity across a form edit.
export function find(root: Node | undefined, path: Path): Node | undefined {
  for (const key of path) {
    root = typeof key === "number" ? root?.items?.[key] : root?.items?.find(n => n.items?.[0]?.value === key);
  }
  return root;
}

export const quote = (s: string) => JSON.stringify(s);
export const splice = (text: string, start: number, end: number, replacement: string) =>
  text.slice(0, start) + replacement + text.slice(end);
export const put = (text: string, path: Path, replacement: string) =>
  edit_footprint_record(text, JSON.stringify(path), replacement, false);
export const append = (text: string, path: Path, record: string) =>
  edit_footprint_record(text, JSON.stringify(path), record, true);
