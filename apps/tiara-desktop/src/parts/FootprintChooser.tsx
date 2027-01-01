import { useEffect, useRef, useState } from "react";
import { FootprintChoiceSession } from "../wasm.ts";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { FootprintPicker, FootprintResult } from "./FootprintCheck";
import { FootprintPreview } from "./FootprintPreview";
import type { FootprintChoice } from "./symbolSelection";
import type { Detail, Footprint, FootprintComparison, Row, SymbolPart } from "./types";

type Preview = {
  id: number; footprint: Footprint; comparison: FootprintComparison;
  geometry: Detail["geometry"]; issue: Detail["geometryIssue"];
};
type SelectionResponse = {
  availability: "Mechanical" | "Applicable" | "Inactive"; status: "Checking" | "Blocked" | "Ready";
  caption: string; libraryDefault: string; issue: string | null; request: number | null;
  choice: FootprintChoice | null; preview: number | null; problem: "Mismatch" | { Message: string } | null;
  picking: boolean; filters: boolean;
};
type ChooserCommand = "ToggleEvent" | "DefaultEvent" | "UnassignedEvent";
type SelectionEvent =
  | { type: ChooserCommand | "DismissEvent" }
  | { type: "SelectedEvent"; id: number; row: Row }
  | { type: "MechanicalEvent"; mechanical: boolean }
  | { type: "FilterEvent"; enabled: boolean }
  | { type: "FailedEvent"; error: string }
  | { type: "ComparedEvent"; comparison: FootprintComparison; part: {
    library?: string; record?: number | null; boardFootprint?: boolean; kind: string; reason?: string;
  } };

// The parent keys this session by symbol ID. Unit and body changes retain the package choice.
export function useFootprintChoice(id: number, symbol: SymbolPart, detail: Detail, onCancel: () => void, mechanical: boolean)
{
  const session = useRef<FootprintChoiceSession | undefined>(undefined);
  const [view, setView] = useState<SelectionResponse>();
  const [preview, setPreview] = useState<Preview>();
  const [mismatch, setMismatch] = useState<FootprintComparison>();
  const [failure, setFailure] = useState("");
  const [selection, setSelection] = useState<{ row?: Row }>({});

  function dispatch(event: SelectionEvent) {
    if (!session.current) { return; }
    const next: SelectionResponse = JSON.parse(session.current.dispatch(JSON.stringify(event)));
    setView(next);
    return next;
  }
  useEffect(() => {
    try {
      session.current = new FootprintChoiceSession(JSON.stringify({
        mechanical, power: !!symbol.power, onBoard: symbol.on_board !== false,
        defaultId: detail.footprint_id, issue: detail.footprint_issue,
        field: symbol.fields.find(f => f.name.toLowerCase() === "footprint")?.value,
      }));
      setView(JSON.parse(session.current.dispatch("null")));
    } catch (why) { setFailure(String(why)); }
    return () => { session.current?.free(); session.current = undefined; };
  }, [id, symbol, detail]);

  const ready = !!view;
  useEffect(() => { if (ready) { dispatch({ type: "MechanicalEvent", mechanical }); } }, [mechanical, ready]);
  const candidate = view?.request;
  useEffect(() => {
    if (candidate == null || mechanical) { return; }
    let active = true;
    const check = !selection.row && detail.footprint_check ? detail.footprint_check : partsLibrary.compare(id, candidate);
    void Promise.all([partsLibrary.detail(candidate), check]).then(([part, comparison]) => {
      if (!active) { return; }
      const result = dispatch({ type: "ComparedEvent", comparison, part: {
        library: part.library, record: part.record, boardFootprint: part.boardFootprint, kind: part.asset.kind,
        reason: part.asset.kind === "unavailableFootprint" ? part.asset.data.reason : undefined,
      } });
      if (result?.problem === "Mismatch") { setMismatch(comparison); }
      if (result && !result.problem && part.asset.kind === "footprint") {
        setPreview({ id: candidate, footprint: part.asset.data, comparison, geometry: part.geometry, issue: part.geometryIssue });
      }
    }).catch(why => { if (active) { dispatch({ type: "FailedEvent", error: String(why) }); } });
    return () => { active = false; };
  }, [candidate, id, selection, detail, mechanical]);

  function select(next?: Row | "unassigned") {
    onCancel();
    if (next && next !== "unassigned") {
      setSelection({ row: next });
      dispatch({ type: "SelectedEvent", id: next.id, row: next });
    } else {
      setSelection({});
      dispatch({ type: next ? "UnassignedEvent" : "DefaultEvent" });
    }
  }
  return {
    id, mechanical, applicable: view?.availability === "Applicable", fields: symbol.fields,
    choice: mechanical ? undefined : view?.choice ?? undefined,
    preview: mechanical || view?.preview == null ? undefined : preview,
    caption: view?.caption ?? "Checking…", libraryDefault: view?.libraryDefault ?? "",
    blocked: view?.status !== "Ready", busy: !view || view.status === "Checking", issue: view?.issue ?? null,
    problem: view?.problem === "Mismatch" ? mismatch : view?.problem?.Message,
    select, view, dispatch, failure,
  };
}

export function FootprintChooser({ state, onCancel }: { state: ReturnType<typeof useFootprintChoice>; onCancel: () => void })
{
  const host = useRef<HTMLDivElement>(null);
  const { id, view, fields, preview, problem, dispatch } = state;
  function focusTrigger() {
    host.current?.querySelector<HTMLButtonElement>(".pad-actions button[aria-expanded]")?.focus();
  }
  function choose(row?: Row | "unassigned") {
    focusTrigger();
    state.select(row);
  }
  function send(command: ChooserCommand) {
    if (command === "ToggleEvent") { onCancel(); dispatch({ type: command }); }
    else { choose(command === "UnassignedEvent" ? "unassigned" : undefined); }
  }
  if (!view) { return state.failure ? <p role="alert">{state.failure}</p> : null; }
  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="FootprintChooserView" send={send} snapshot={{ state: view, issue: preview?.issue }} slots={{
      picker: <FootprintPicker id={id} fields={fields} choose={choose} useFilters={view.filters}
        setUseFilters={enabled => dispatch({ type: "FilterEvent", enabled })}
        onDismiss={() => { focusTrigger(); dispatch({ type: "DismissEvent" }); }} />,
      problem: problem && typeof problem !== "string" && <FootprintResult result={problem} fields={fields} />,
      preview: preview && <FootprintPreview key={preview.id} footprint={preview.footprint}
        geometry={preview.geometry} defaultNumbers fitSmdNumbers />,
      mapping: preview && <FootprintResult result={preview.comparison} fields={fields} />,
    }} />
  </div>;
}
