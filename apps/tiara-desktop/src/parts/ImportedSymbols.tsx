import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { native, partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { SymbolInventory } from "../wasm.ts";
import { Icon } from "../Icon";
import { SymbolPreview } from "./LibraryDrawing";
import { FootprintChooser, useFootprintChoice } from "./FootprintChooser";
import { PartMetadata } from "./PartMetadata";
import { mechanicalHint, packageBonds, symbolPlacement, symbolUnits, unitStyles, type SymbolSelection } from "./symbolSelection";
import type { Detail, LibraryChange, Page, Row, SavedLibrary, SymbolPart } from "./types";
import "./importedPreview.css";

export type ImportedProps = {
  available: boolean;
  canPlace: boolean;
  managerOpen: boolean;
  onManage: (initial?: SymbolSelection, library?: SavedLibrary, onChanged?: (change?: LibraryChange) => void) => void;
  onPlace: (selection: SymbolSelection, name: string) => void;
};
type Actions = ImportedProps & { onCancel: () => void };
type Choice = Pick<SymbolSelection, "unit" | "style">;
type Metadata = [string, string][];
type PreviewCommand = { Choose: Choice } | { Metadata: Metadata } | { Place: Choice } | { Inspect: Choice };

type SavedProps = Actions & { id: number; library?: SavedLibrary };

export function SavedPreview(props: SavedProps)
{
  const { id } = props;
  const [detail, setDetail] = useState<Detail>();
  const [error, setError] = useState("");
  useEffect(() =>
  {
    let active = true;
    void partsLibrary.detail(id).then(result =>
    {
      if (!active) { return; }
      if (result.asset.kind !== "symbol") { throw new Error("This symbol is no longer available."); }
      setDetail(result);
    }).catch(why => { if (active) { setError(String(why)); } });
    return () => { active = false; };
  }, [id]);

  if (error || detail?.asset.kind !== "symbol") { return <Rsx view="ImportedNotice" snapshot={{ error }} />; }
  return <SymbolDetails {...props} detail={detail} symbol={detail.asset.data} />;
}

function SymbolDetails({ id, library, available, canPlace, onCancel, onManage, onPlace, detail, symbol }:
  SavedProps & { detail: Detail; symbol: SymbolPart })
{
  const options = useMemo(() => symbolUnits(symbol).map(unit => [unit, unitStyles(symbol, unit)] as const), [symbol]);
  const [choice, mirror] = useState<Choice>(() => ({ unit: options[0][0], style: options[0][1][0] ?? 1 }));
  const [rows, setRows] = useState<Metadata>([]);
  const { unit, style } = choice;
  const { mechanical, supported } = symbolPlacement(symbol, unit, style);
  const footprint = useFootprintChoice(id, symbol, detail, onCancel, mechanical);
  function send(command: PreviewCommand)
  {
    if ("Choose" in command) { onCancel(); return mirror(command.Choose); }
    if ("Metadata" in command) return setRows(command.Metadata);
    const selection = { id, ...("Place" in command ? command.Place : command.Inspect), footprint: footprint.choice };
    if ("Place" in command) onPlace(selection, symbol.name);
    else onManage(selection);
  }
  return <Rsx view="ImportedPreview" send={send} snapshot={{
    available, canPlace, library: detail.library ?? library?.name, format: library?.format,
    name: symbol.name, pinCount: symbol.pins.length, fields: symbol.fields, options, styles: symbol.body_styles,
    footprint: { caption: footprint.caption, libraryDefault: footprint.libraryDefault, blocked: footprint.blocked, busy: footprint.busy },
    placement: { mechanical, supported, package: !!packageBonds(detail, unit) }, mechanicalHint,
  }} slots={{
    drawing: <SymbolPreview symbol={symbol} unit={unit} style={style} iecReference={detail.iecReference} />,
    footprint: <FootprintChooser state={footprint} onCancel={onCancel} />,
    metadata: <PartMetadata rows={rows} />,
  }} />;
}

export const allComponents = "*";
export const libraryGroup = (name: string) => "library:" + name;

type InventoryEvent =
  | { Configure: { active: boolean; group: string } }
  | { Reload: LibraryChange | null } | { Libraries: SavedLibrary[] } | { Failed: string }
  | { Results: Page } | { SearchFailed: string } | { Select: number | null } | { Reset: number };
type InventoryResponse = {
  libraries: SavedLibrary[]; library?: SavedLibrary | null; target?: SavedLibrary | null;
  selected?: Row | null; page?: Page | null; offset: number; pending: boolean; error: string;
  load?: number | null; search?: string | null; changeGroup?: string | null;
};

export function useSymbolGroups(active: boolean, group: string, query: string, setGroup: (name: string) => void)
{
  const session = useRef<SymbolInventory | undefined>(undefined);
  const [ready, setReady] = useState(false);
  const [view, setView] = useState<InventoryResponse>({ libraries: [], offset: 0, pending: false, error: "" });
  function dispatch(event: InventoryEvent)
  {
    if (!session.current) return;
    const updated: InventoryResponse = JSON.parse(session.current.dispatch(JSON.stringify(event)));
    setView(updated);
    if (updated.changeGroup != null) setGroup(updated.changeGroup);
  }
  useEffect(() => {
    try {
      session.current = new SymbolInventory();
      setReady(true);
    } catch (why) { setView(old => ({ ...old, error: String(why) })); }
    return () => { session.current?.free(); session.current = undefined; };
  }, []);
  useLayoutEffect(() => {
    if (ready) dispatch({ Configure: { active: active && native, group } });
  }, [ready, active, group]);

  const { load, search, offset } = view;
  useEffect(() => {
    if (load == null) return;
    let current = true;
    void partsLibrary.libraries()
      .then(items => { if (current) dispatch({ Libraries: Array.isArray(items) ? items : [] }); })
      .catch(why => { if (current) dispatch({ Failed: String(why) }); });
    return () => { current = false; };
  }, [load]);

  useEffect(() => {
    if (search == null) return;
    let current = true;
    const timer = window.setTimeout(() => {
      void partsLibrary.symbols(query, offset, search)
        .then(page => { if (current) dispatch({ Results: page }); })
        .catch(why => { if (current) dispatch({ SearchFailed: String(why) }); });
    }, query ? 150 : 0);
    return () => { current = false; window.clearTimeout(timer); };
  }, [search, query, offset]);

  return {
    libraries: view.libraries, library: view.library ?? undefined, target: view.target ?? undefined,
    page: view.page ?? undefined, selected: view.selected ?? undefined, offset, error: view.error, pending: view.pending,
    reset: (next = 0) => dispatch({ Reset: next }),
    select: (id?: number) => dispatch({ Select: id ?? null }),
    reload: (change?: LibraryChange) => dispatch({ Reload: change ?? null }),
  };
}

type RowCommand = "Scroll" | { Choose: number };
export function SavedRows({ rows, selected, onChoose }: { rows: Row[]; selected?: Row; onChoose: (id: number) => void })
{
  const root = useRef<HTMLDivElement>(null);
  function send(command: RowCommand)
  {
    if (command === "Scroll") root.current?.querySelector("[aria-pressed=true]")?.scrollIntoView({ block: "nearest" });
    else onChoose(command.Choose);
  }
  return <div ref={root} style={{ display: "contents" }}>
    <Rsx view="ImportedRows" snapshot={{ rows, selected: selected?.id }} send={send} slots={{ circuit: <Icon name="circuit" /> }} />
  </div>;
}

export function Pages({ saved, models, offset, builtIn, onPage }: {
  saved: number; models: number; offset: number; builtIn: number; onPage: (offset: number) => void;
})
{
  return <Rsx view="ImportedPages" snapshot={{ saved, models, offset, builtIn }}
    send={(command: { offset: number }) => onPage(command.offset)} />;
}
