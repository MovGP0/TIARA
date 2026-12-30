// The layout owns only tab identities. Documents and their undo stacks live in Workspace.
export interface Group { id: string; tabs: string[]; selected: string }
export interface Split { id: string; axis: "x" | "y"; ratio: number; first: Layout; second: Layout }
export type Layout = Group | Split;
export type Zone = "left" | "right" | "top" | "bottom" | "center";
export interface Target { group: string; zone: Zone; before?: string }

export function groups(node: Layout): Group[] {
  return "tabs" in node ? [node] : [...groups(node.first), ...groups(node.second)];
}

function transform(node: Layout, change: (g: Group) => Layout | null): Layout | null {
  if ("tabs" in node) { return change(node); }
  const first = transform(node.first, change);
  const second = transform(node.second, change);
  if (!first || !second) { return first ?? second; }
  return first === node.first && second === node.second ? node : { ...node, first, second };
}

// Reconcile new, closed and floating tabs without adopting backend insertion order on each edit.
export function reconcile(node: Layout, ids: string[], active: string): Layout {
  const valid = new Set(ids);
  const pruned = transform(node, g => {
    const tabs = g.tabs.filter(id => valid.delete(id));
    if (!tabs.length) { return null; }
    if (tabs.length === g.tabs.length) { return g; }
    const selected = tabs.includes(g.selected) ? g.selected : tabs[Math.min(g.tabs.indexOf(g.selected), tabs.length - 1)];
    return { ...g, tabs, selected };
  });
  if (!pruned) { return { id: "root", tabs: ids, selected: ids.includes(active) ? active : ids[0] }; }
  const panes = groups(pruned);
  const target = panes.find(g => g.tabs.includes(active)) ?? panes[0];
  return transform(pruned, g => {
    if (g !== target) { return g; }
    const tabs = valid.size ? [...g.tabs, ...valid] : g.tabs;
    const selected = tabs.includes(active) ? active : g.selected;
    return tabs === g.tabs && selected === g.selected ? g : { ...g, tabs, selected };
  })!;
}

export function move(node: Layout, tab: string, target: Target, key: string): Layout {
  const panes = groups(node);
  const from = panes.find(g => g.tabs.includes(tab));
  const to = panes.find(g => g.id === target.group);
  if (!from || !to || (from === to && (target.before === tab || from.tabs.length === 1))) { return node; }
  return transform(node, g => {
    if (g !== from && g !== to) { return g; }
    const tabs = g.tabs.filter(t => t !== tab);
    if (g === to && target.zone === "center") {
      const index = target.before ? tabs.indexOf(target.before) : -1;
      tabs.splice(index < 0 ? tabs.length : index, 0, tab);
      return { ...g, tabs, selected: tab };
    }
    if (!tabs.length) { return null; }
    const remaining = { ...g, tabs, selected: g.selected === tab ? tabs[Math.min(g.tabs.indexOf(tab), tabs.length - 1)] : g.selected };
    if (g !== to) { return remaining; }
    const added = { id: key, tabs: [tab], selected: tab };
    const leading = target.zone === "left" || target.zone === "top";
    return { id: "split-" + key, axis: ["left", "right"].includes(target.zone) ? "x" : "y", ratio: 0.5,
      first: leading ? added : remaining, second: leading ? remaining : added };
  })!;
}

export function resize(node: Layout, id: string, ratio: number): Layout {
  if ("tabs" in node) { return node; }
  if (node.id === id) { return { ...node, ratio: Math.max(0.15, Math.min(0.85, ratio)) }; }
  return { ...node, first: resize(node.first, id, ratio), second: resize(node.second, id, ratio) };
}

export interface Rect { left: number; top: number; width: number; height: number }
export function geometry(root: Layout, width: number, height: number) {
  const panes: { group: Group; rect: Rect }[] = [];
  const bars: { split: Split; bounds: Rect; rect: Rect }[] = [];
  function visit(node: Layout, bounds: Rect) {
    if ("tabs" in node) { panes.push({ group: node, rect: bounds }); return; }
    const horizontal = node.axis === "x";
    const length = horizontal ? "width" : "height";
    const start = horizontal ? "left" : "top";
    const free = Math.max(0, bounds[length] - 6);
    const min = Math.min(free / 2, horizontal ? 190 : 130);
    const first = Math.max(min, Math.min(free - min, Math.round(free * node.ratio)));
    visit(node.first, { ...bounds, [length]: first });
    bars.push({ split: node, bounds, rect: { ...bounds, [start]: bounds[start] + first, [length]: 6 } });
    visit(node.second, { ...bounds, [start]: bounds[start] + first + 6, [length]: free - first });
  }
  visit(root, { left: 0, top: 0, width, height });
  return { panes, bars };
}

export function zoneAt(x: number, y: number): Zone {
  const edge = Math.min(x, y, 1 - x, 1 - y);
  if (edge > 0.23) { return "center"; }
  if (edge === x) { return "left"; }
  if (edge === 1 - x) { return "right"; }
  return edge === y ? "top" : "bottom";
}
