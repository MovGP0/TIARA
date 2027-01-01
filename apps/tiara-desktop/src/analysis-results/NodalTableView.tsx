import { useRef, useState } from "react";
import type { NodalCategory, NodalTable } from "../analysis";
import type { TableLocation } from "./tableLocation";
import { saveNodalTable } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import "./nodal-table.css";

type NodalCommand =
  | { type: "locate"; index: number }
  | { type: "save"; categories: NodalCategory[] }
  | { type: "clear" | "scroll" };

export function NodalTableView({ resultId, table, matches, miss, onLocate }: TableLocation & { resultId: string; table: NodalTable })
{
  const host = useRef<HTMLDivElement>(null);
  const [saving, setSaving] = useState(false);
  const [file, setFile] = useState("");
  const [error, setError] = useState("");

  async function dispatch(command: NodalCommand) {
    switch (command.type) {
      case "locate": return onLocate?.(table.rows[command.index]);
      case "scroll":
        requestAnimationFrame(() => host.current?.querySelector('tr[aria-current="true"]')
          ?.scrollIntoView({ block: "nearest", inline: "nearest" }));
        return;
      case "clear": setFile(""); setError(""); return;
      case "save":
        if (saving) { return; }
        setSaving(true); setFile(""); setError("");
        try { setFile(await saveNodalTable(resultId, command.categories) ?? ""); }
        catch (reason) { setError(String(reason)); }
        finally { setSaving(false); }
    }
  }

  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="NodalTableView" send={dispatch} snapshot={{
      table, saving, file, error, locate: !!onLocate, miss: !!miss,
      matches: table.rows.flatMap((row, i) => matches?.has(row) ? [i] : []),
    }} />
  </div>;
}
