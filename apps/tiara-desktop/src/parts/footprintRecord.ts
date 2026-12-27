// Track token spans for local form edits. The native parser validates the complete
// result. Rebuilding an entire record here would lose unknown KiCad extensions.
export type Path = (string | number)[];
export type Node = { start: number; end: number; value: string; items?: Node[] };

export function parse(text: string): Node | undefined
{
  const stack: Node[] = [];
  let root: Node | undefined;
  for (const token of text.matchAll(/\s+|;[^\n]*|"(?:\\[\s\S]|[^"\\])*"|[()]|[^\s();"]+|./g))
  {
    const start = token.index!;
    const raw = token[0];
    if (/^[\s;]/.test(raw)) { continue; }
    if (raw === ")")
    {
      const current = stack.pop();
      if (!current) { return; }
      current.end = start + 1;
      continue;
    }
    if (raw === '"') { return; }
    const value = raw.startsWith('"') ? raw.slice(1, -1).replace(/\\(["\\nrt])/g, (_, c) =>
      c === "n" ? "\n" : c === "r" ? "\r" : c === "t" ? "\t" : c) : raw;
    const node: Node = { start, end: start + raw.length, value };
    if (stack.length) { stack.at(-1)!.items!.push(node); }
    else if (!root) { root = node; }
    else { return; }
    if (raw === "(") { node.items = []; stack.push(node); }
  }
  return stack.length ? undefined : root;
}

function child(parent: Node | undefined, key: number | string)
{
  return typeof key === "number" ? parent?.items?.[key]
    : parent?.items?.find(n => n.items?.[0]?.value === key);
}

export function find(root: Node | undefined, path: Path)
{
  for (const key of path) { root = child(root, key); }
  return root;
}

export const quote = (s: string) => JSON.stringify(s);
export const words = (s: string) => s.split(/\s+/).filter(Boolean);

export function splice(text: string, start: number, end: number, replacement: string)
{
  return text.slice(0, start) + replacement + text.slice(end);
}

// A missing sub-list is created from the inside out. Numeric tuples have
// zero defaults except model scales, which default to unity.
export function put(text: string, path: Path, replacement: string): string
{
  const root = parse(text);
  if (!root) { return text; }
  const original = find(root, path);
  if (original) { return splice(text, original.start, original.end, replacement); }
  const key = path.at(-1);
  if (typeof key === "number")
  {
    const parent = find(root, path.slice(0, -1));
    const tag = path.at(-2);
    const fill = path.includes("scale") || tag === "size" ? "1" : "0";
    const count = parent?.items?.length ?? 1;
    const tuple = [...Array(Math.max(0, key - count)).fill(fill), replacement];
    if (!parent)
    {
      const arity = tag === "xyz" ? 3 : ["at", "offset", "size"].includes(String(tag)) ? 2 : key;
      while (tuple.length < arity) { tuple.push(fill); }
      return put(text, path.slice(0, -1), "(" + tag + " " + tuple.join(" ") + ")");
    }
    replacement = tuple.join(" ");
  }
  const parent = find(root, path.slice(0, -1));
  if (!parent) { return put(text, path.slice(0, -1), "(" + path.at(-2) + " " + replacement + ")"); }
  return splice(text, parent.end - 1, parent.end - 1, " " + replacement);
}

export function append(text: string, path: Path, record: string)
{
  const parent = find(parse(text), path);
  return parent ? splice(text, parent.end - 1, parent.end - 1, " " + record)
    : put(text, path, "(" + path.at(-1) + " " + record + ")");
}
