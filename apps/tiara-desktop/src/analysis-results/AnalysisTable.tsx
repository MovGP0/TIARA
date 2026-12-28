import { useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { AnalysisRun, ResultCell } from "../analysis";
import "./analysis-table.css";

const pageSize = 100;

function exact(value: ResultCell)
{
  return Object.is(value, -0) ? "-0" : String(value);
}

/** Source columns stay in solver order even when the diagram has been rearranged. */
export function AnalysisTable({ table, children }: { table: AnalysisRun["table"]; children?: ReactNode })
{
  const { columns, rows } = table;
  const hint = useId();
  const [full, setFull] = useState(false);
  const [position, setPosition] = useState({ row: 0, column: 0 });
  const active = useRef<HTMLTableCellElement>(null);
  const moving = useRef(false);
  const row = Math.max(0, Math.min(position.row, rows.length - 1));
  const column = Math.max(0, Math.min(position.column, columns.length - 1));
  const first = Math.floor(row / pageSize) * pageSize;
  const end = Math.min(first + pageSize, rows.length);

  useLayoutEffect(() =>
  {
    if (moving.current)
    {
      moving.current = false;
      active.current?.focus({ preventScroll: true });
      active.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }, [position]);

  function move(nextRow: number, nextColumn: number)
  {
    moving.current = true;
    setPosition({
      row: Math.max(0, Math.min(nextRow, rows.length - 1)),
      column: Math.max(0, Math.min(nextColumn, columns.length - 1)),
    });
  }

  function navigate(event: KeyboardEvent<HTMLTableElement>)
  {
    const control = event.ctrlKey || event.metaKey;
    if (event.altKey || event.shiftKey) { return; }
    if (control && event.key.toLowerCase() === "c")
    {
      // Let the browser dispatch copy here instead of copying the chart or schematic.
      event.stopPropagation();
      return;
    }
    if (control && event.key !== "Home" && event.key !== "End") { return; }
    switch (event.key)
    {
      case "ArrowUp": move(row - 1, column); break;
      case "ArrowDown": move(row + 1, column); break;
      case "ArrowLeft": move(row, column - 1); break;
      case "ArrowRight": move(row, column + 1); break;
      case "PageUp": move(row - pageSize, column); break;
      case "PageDown": move(row + pageSize, column); break;
      case "Home": move(control ? 0 : row, 0); break;
      case "End": move(control ? rows.length - 1 : row, columns.length - 1); break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  if (!rows.length || !columns.length) { return <p className="result-no-data">No recorded values.</p>; }
  return <div className="run-results analysis-table">
    {children}
    <div className="analysis-table-scroll">
      <table aria-label="Analysis values" aria-describedby={hint} aria-rowcount={rows.length + 1}
        onKeyDown={navigate} onCopy={event =>
        {
          if (event.target !== active.current || !window.getSelection()?.isCollapsed) { return; }
          event.preventDefault();
          event.clipboardData.setData("text/plain", exact(rows[row][column]));
        }}>
        <thead><tr aria-rowindex={1}>{columns.map((name, index) => <th scope="col" key={index}>{name}</th>)}</tr></thead>
        <tbody key={String(full)}>{rows.slice(first, end).map((sample, offset) =>
        {
          const index = first + offset;
          return <tr key={index} aria-rowindex={index + 2}>{sample.map((value, field) =>
          {
            const selected = row === index && column === field;
            const raw = exact(value);
            return <td key={field} title={raw} tabIndex={selected ? 0 : -1} ref={selected ? active : null}
              aria-label={raw} onFocus={() => { if (!selected) { setPosition({ row: index, column: field }); } }}>
              {full || typeof value !== "number" ? raw : value.toPrecision(7)}
            </td>;
          })}</tr>;
        })}</tbody>
      </table>
    </div>
    <div className="table-pages">
      <label><input type="checkbox" checked={full} onChange={event => setFull(event.target.checked)} />Full precision</label>
      <button disabled={first === 0} aria-label="Previous analysis rows" onClick={() => move(first - pageSize, column)}>Previous</button>
      <span aria-live="polite">Rows {first + 1}–{end} of {rows.length}</span>
      <button disabled={end === rows.length} aria-label="Next analysis rows" onClick={() => move(end, column)}>Next</button>
    </div>
    <span id={hint} hidden>Use arrow keys to move between cells, Page Up and Page Down to move by 100 rows, and Copy for the exact value.</span>
  </div>;
}
