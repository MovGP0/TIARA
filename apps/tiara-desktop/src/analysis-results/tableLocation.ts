import type { NodalRow, NodalTable } from "../analysis";
import type { NodalProbeTarget } from "../nodal-probe";

export type TablePick = NodalProbeTarget | { resultId: string; row: number };

export interface TableLocation
{
  matches?: Set<NodalRow>;
  miss?: boolean;
  onLocate?: (row: NodalRow) => void;
}

function locate(rows: NodalRow[], pick: TablePick | undefined, selected: number[]): NodalRow[]
{
  if (pick)
  {
    if ("row" in pick) { return rows[pick.row] ? [rows[pick.row]] : []; }
    // A hit wire disambiguates a crossing. A pin identifies a node, while
    // a click on the component body identifies the component itself.
    const { wire } = pick;
    if (wire != null) { return rows.filter(row => row.wires.includes(wire)); }
    const pins = rows.filter(row => row.category === "node" && row.pins.some(p => p.x === pick.at.x && p.y === pick.at.y));
    if (pins.length) { return pins.length === 1 ? pins : []; }
    return pick.part == null ? [] : rows.filter(row => row.part === pick.part);
  }
  if (!selected.length) { return []; }
  const ids = new Set(selected);
  return rows.filter(row => (row.part != null && ids.has(row.part)) || row.wires.some(id => ids.has(id)));
}

/** Both directions refer to the current solved page. No selection edits are sent to the schematic. */
export function tableLocation(table: NodalTable | undefined, pick: TablePick | undefined, selected: number[])
{
  if (!table) { return; }
  const rows = locate(table.rows, pick, selected);
  const objects = pick && new Set(rows.flatMap(row => row.part == null ? row.wires : [row.part]));
  const pins = pick && rows.length === 1 && rows[0].category === "node" && !rows[0].wires.length ? rows[0].pins : undefined;
  return { matches: new Set(rows), miss: !!pick && !rows.length, objects, pins };
}
