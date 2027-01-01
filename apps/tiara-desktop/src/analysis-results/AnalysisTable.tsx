import { useId, useMemo, useRef, type ReactNode } from "react";
import type { AnalysisRun } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import "./analysis-table.css";

type TableCommand = { type: "focus" };

/** Retain exact solver values, including the sign of zero lost by JSON.stringify. */
export function AnalysisTable({ table, children }: { table: AnalysisRun["table"]; children?: ReactNode })
{
  const hint = useId();
  const host = useRef<HTMLDivElement>(null);
  const rows = useMemo(() => table.rows.map(row => row.map(value =>
    Object.is(value, -0) ? "-0" : String(value))), [table.rows]);

  function dispatch(_command: TableCommand) {
    queueMicrotask(() => {
      const active = host.current?.querySelector<HTMLElement>('td[tabindex="0"]');
      active?.focus({ preventScroll: true });
      active?.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  }
  return <div ref={host} style={{ display: "contents" }} onCopy={event => {
    const target = event.target;
    if (!(target instanceof HTMLTableCellElement) || target.tabIndex !== 0 || !window.getSelection()?.isCollapsed) { return; }
    event.preventDefault();
    event.clipboardData.setData("text/plain", target.title);
  }}>
    <Rsx view="AnalysisTable" send={dispatch} snapshot={{ columns: table.columns, rows, hint }} slots={{ children }} />
  </div>;
}
