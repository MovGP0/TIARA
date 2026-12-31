import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { FootprintPicker, FootprintResult } from "./FootprintCheck";
import { FootprintPreview } from "./FootprintPreview";
import type { FootprintChoice } from "./symbolSelection";
import type { Detail, Footprint, FootprintComparison, Row, SymbolPart } from "./types";

type Preview = {
  id: number; footprint: Footprint; comparison: FootprintComparison;
  geometry: Detail["geometry"]; issue: Detail["geometryIssue"];
};
type Assignment = { choice?: FootprintChoice; preview?: Preview };
type Request = { id: number; row?: Row };

// Pad matching covers the entire package, so changing only the unit or body
// style keeps the same assignment. The enclosing preview is keyed by symbol ID.
export function useFootprintChoice(id: number, symbol: SymbolPart, detail: Detail, onCancel: () => void, mechanical: boolean)
{
  const applicable = !mechanical && !symbol.power && symbol.on_board !== false;
  const field = symbol.fields.find(f => f.name.toLowerCase() === "footprint")?.value.trim();
  const libraryDefault = field && field !== "~" ? field : "";
  const defaultId = detail.footprint_id;
  const [assignment, setAssignment] = useState<Assignment>({});
  const [pending, setRequest] = useState<Request | undefined>(
    applicable && defaultId != null ? { id: defaultId } : undefined);
  const [problem, setProblem] = useState<string | FootprintComparison>();
  // Omit the choice to retain the library field. No electrical comparison
  // can validate physical fit for a pinless part.
  const request = mechanical ? undefined : pending;
  const { choice, preview }: Assignment = mechanical ? {} : assignment;

  useEffect(() =>
  {
    if (!request) { return; }
    let active = true;
    const { id: candidate, row } = request;
    const check = !row && detail.footprint_check ? detail.footprint_check : partsLibrary.compare(id, candidate);
    void Promise.all([partsLibrary.detail(candidate), check]).then(([part, comparison]) =>
    {
      if (!active) { return; }
      const { library, name } = comparison;
      const record = comparison.record ?? null;
      if ((row && (row.library !== library || row.name !== name || (row.record ?? null) !== record)) ||
        (part.library && part.library !== library) || (part.record ?? null) !== record)
      {
        throw new Error("The footprint changed. Search again to check its current pads.");
      }
      if (part.boardFootprint) { throw new Error("Choose a standalone footprint. This one belongs to a board."); }
      if (part.asset.kind === "unavailableFootprint") { throw new Error(part.asset.data.reason); }
      if (part.asset.kind !== "footprint") { throw new Error("The selected footprint is unavailable."); }
      if (!comparison.check.mapping?.length) { setProblem(comparison); return; }
      if (row && comparison.check.external_pins?.length)
      {
        throw new Error("PCB transfer cannot map off-board contacts " + comparison.check.external_pins.join(", ") + ".");
      }
      setAssignment({
        choice: row ? { kind: "selected", id: candidate, library, name } : undefined,
        preview: { id: candidate, footprint: part.asset.data, comparison, geometry: part.geometry, issue: part.geometryIssue },
      });
    }).catch(why => { if (active) { setProblem(String(why)); } })
      .finally(() => { if (active) { setRequest(undefined); } });
    return () => { active = false; };
  }, [id, request, detail]);

  function select(next?: Row | "unassigned")
  {
    onCancel();
    setProblem(undefined);
    if (next && next !== "unassigned") { setRequest({ id: next.id, row: next }); }
    else if (!next && defaultId != null) { setRequest({ id: defaultId }); }
    else
    {
      setRequest(undefined);
      setAssignment(next ? { choice: { kind: "unassigned" } } : {});
    }
  }
  const unresolved = (applicable || (mechanical && defaultId == null)) && !choice && !preview && libraryDefault;
  const caption = mechanical && libraryDefault && defaultId != null ? libraryDefault
    : preview ? preview.comparison.library + ":" + preview.comparison.name
    : unresolved ? (request ? "Checking…" : "Unresolved · " + libraryDefault) : "Unassigned";
  const blocked = !!request || (applicable && !choice && !preview && defaultId != null && !detail.footprint_issue);
  return { id, applicable, mechanical, choice, preview, caption, libraryDefault, problem, select, blocked,
    busy: !!request, fields: symbol.fields, issue: unresolved ? detail.footprint_issue : null };
}

export function FootprintChooser({ state, onCancel }: { state: ReturnType<typeof useFootprintChoice>; onCancel: () => void })
{
  const [picking, setPicking] = useState(false);
  const [useFilters, setUseFilters] = useState(true);
  const trigger = useRef<HTMLButtonElement>(null);
  const { id, applicable, choice, preview, caption, problem, busy, fields, libraryDefault } = state;
  function dismiss()
  {
    setPicking(false);
    trigger.current?.focus();
  }
  function choose(row?: Row | "unassigned")
  {
    dismiss();
    state.select(row);
  }
  return <section aria-label="PCB footprint" className="sidebar-footprint">
    <strong>PCB footprint</strong>
    <div>{caption}</div>
    {state.mechanical && libraryDefault && <>
      <small>Placement keeps the library footprint. Physical fit is unverified.</small>
      {state.issue && <p>{state.issue}</p>}
    </>}
    {applicable && <>
      <div className="pad-actions">
        <button ref={trigger} type="button" aria-expanded={picking} disabled={busy && !choice && !preview}
          onClick={() => { onCancel(); setPicking(!picking); }}>
          {picking ? "Cancel search" : "Choose footprint…"}
        </button>
        {(choice?.kind === "selected" || (!choice && libraryDefault)) &&
          <button type="button" onClick={() => choose("unassigned")}>Unassign footprint</button>}
        {choice && libraryDefault && <button type="button" onClick={() => choose()}>Use library default</button>}
      </div>
      {picking && <FootprintPicker id={id} fields={fields} choose={choose} useFilters={useFilters}
        setUseFilters={setUseFilters} onDismiss={dismiss} />}
      {busy && <small role="status">Checking footprint…</small>}
      {problem && <div role="alert">{typeof problem === "string" ? problem : <FootprintResult result={problem} fields={fields} />}</div>}
      {state.issue && <p>{state.issue}</p>}
      {preview && <>
        <FootprintPreview key={preview.id} footprint={preview.footprint} geometry={preview.geometry} defaultNumbers fitSmdNumbers />
        {preview.issue && <p>{preview.issue}</p>}
        <details><summary>Pin and pad mapping</summary><FootprintResult result={preview.comparison} fields={fields} /></details>
      </>}
    </>}
  </section>;
}
