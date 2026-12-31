import { useEffect, useRef, useState } from "react";
import { native, partsLibrary } from "../bridge";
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
const pageSize = 100;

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

  if (error) { return <p className="library-message" role="alert">{error}</p>; }
  if (detail?.asset.kind !== "symbol") { return <p className="library-message" role="status">Loading symbol…</p>; }
  return <SymbolDetails {...props} detail={detail} symbol={detail.asset.data} />;
}

function SymbolDetails({ id, library, available, canPlace, onCancel, onManage, onPlace, detail, symbol }:
  SavedProps & { detail: Detail; symbol: SymbolPart })
{
  const units = symbolUnits(symbol);
  const [unit, setUnit] = useState(units[0]);
  const styles = unitStyles(symbol, unit);
  const [style, setStyle] = useState(styles[0] ?? 1);
  const { mechanical, supported } = symbolPlacement(symbol, unit, style);
  const footprint = useFootprintChoice(id, symbol, detail, onCancel, mechanical);
  const selection: SymbolSelection = { id, unit, style, footprint: footprint.choice };
  const rows: [string, string][] = [
    ["Library", detail.library ?? library?.name ?? "—"], ["Name", symbol.name], ["Unit", String(unit)],
  ];
  if (symbol.body_styles[style-1]) { rows.push(["Body style", symbol.body_styles[style-1]]); }
  rows.push(["Footprint", footprint.caption]);
  if (!mechanical && footprint.libraryDefault) { rows.push(["Library footprint", footprint.libraryDefault]); }
  for (const { name, value } of symbol.fields)
  {
    if (name.toLowerCase() === "footprint" || name === "TIARA_Bonds" || name === "TIARA_PackageBonds") { continue; }
    if (value && value !== "~") { rows.push([name === "Reference" ? "Library reference" : name, value]); }
  }
  return <section className="model-details imported-preview" aria-label="Component details">
    <div className="imported-selection">
      <strong>{symbol.name}</strong>
      <SymbolPreview symbol={symbol} unit={unit} style={style} iecReference={detail.iecReference} />
      {units.length > 1 && <label className="library-filter">Unit<select value={unit} onChange={event =>
      {
        onCancel();
        const next = Number(event.target.value);
        const options = unitStyles(symbol, next);
        setUnit(next);
        if (!options.includes(style)) { setStyle(options[0] ?? 1); }
      }}>{units.map(n => <option key={n}>{n}</option>)}</select></label>}
      {styles.length > 1 && <label className="library-filter">Body style<select value={style} onChange={event =>
      {
        onCancel(); setStyle(Number(event.target.value));
      }}>{styles.map(n => <option key={n} value={n}>{symbol.body_styles[n-1]}</option>)}</select></label>}
      <FootprintChooser state={footprint} onCancel={onCancel} />
      <PartMetadata rows={rows} />
      {library?.format === "tld" && !symbol.pins.length ? <p>No matching DDB symbol. This catalogue record is available for inspection only.</p>
        : !canPlace ? <p>Open an editable TIARA draft to place symbols.</p>
        : !supported ? <p>Preview only. Inspect the pins for details.</p>
        : mechanical ? <p>{mechanicalHint}</p>
        : packageBonds(detail, unit) ? <p>Place starts a new package. Use Inspect to choose an existing package.</p> : null}
    </div>
    <div className="imported-actions">
      <button disabled={!canPlace || !supported || footprint.blocked} onClick={() => onPlace(selection, symbol.name)}>Place symbol</button>
      <button disabled={!available || footprint.busy} onClick={() => onManage(selection)}>Inspect…</button>
    </div>
  </section>;
}

export const allComponents = "*";
export const libraryGroup = (name: string) => "library:" + name;

export function useSymbolGroups(active: boolean, group: string, query: string, setGroup: (name: string) => void)
{
  const [libraries, setLibraries] = useState<SavedLibrary[]>([]);
  const [change, setChange] = useState<LibraryChange>();
  const [error, setError] = useState("");
  const [searchError, setSearchError] = useState("");
  const [loading, setLoading] = useState(false);
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page>();
  const [selectedId, select] = useState<number>();
  const library = libraries.find(item => group === libraryGroup(item.name));
  const selected = page?.rows.find(row => row.id === selectedId);
  const target = library ?? libraries.find(item => item.name === selected?.library);
  const search = active && libraries.length > 0 && (!!library || !group || group === allComponents);
  const [refresh, setRefresh] = useState(0);

  function reset(next = 0)
  {
    setPage(undefined); setOffset(next); select(undefined); setSearchError("");
  }
  function reload(changed?: LibraryChange)
  {
    reset(); setLibraries([]); setChange(changed); setRefresh(n => n+1);
    setGroup(changed ? libraryGroup(changed.name) : allComponents);
  }

  useEffect(() =>
  {
    reset(); setError("");
    if (!active || !native) { return; }
    let current = true;
    setLoading(true);
    void partsLibrary.libraries().then(result =>
    {
      if (!current) { return; }
      const items = Array.isArray(result) ? result : [];
      setLibraries(items);
      if (group.startsWith("library:") && !items.some(item => libraryGroup(item.name) === group)) { setGroup(allComponents); }
      if (change?.id !== undefined)
      {
        const item = items.find(row => row.name === change.name);
        // Within an unfiltered library, IDs are contiguous from its revision.
        if (item && change.id >= item.revision && change.id < item.revision + item.count)
        {
          setOffset(Math.floor((change.id-item.revision) / pageSize) * pageSize);
          select(change.id);
        }
      }
    }).catch(why => { if (current) { setError(String(why)); } })
      .finally(() => { if (current) { setLoading(false); setChange(undefined); } });
    return () => { current = false; };
  }, [active, refresh]);

  useEffect(() =>
  {
    if (!search || loading) { return; }
    let current = true;
    const timer = window.setTimeout(() =>
    {
      void partsLibrary.symbols(query, offset, library?.name ?? "")
        .then(result => { if (current) { setPage(result); } })
        .catch(why => { if (current) { setSearchError(String(why)); } });
    }, query ? 150 : 0);
    return () => { current = false; window.clearTimeout(timer); };
  }, [search, loading, query, offset, library]);

  return { libraries, library, target, page, selected, offset, reset, select, reload,
    error: error || searchError, pending: (loading || (search && !page)) && !error && !searchError };
}

export function SavedRows({ rows, selected, onChoose }: { rows: Row[]; selected?: Row; onChoose: (id: number) => void })
{
  const current = useRef<HTMLButtonElement>(null);
  useEffect(() => { current.current?.scrollIntoView({ block: "nearest" }); }, [selected]);
  return rows.map(row => <button key={row.id} aria-pressed={selected === row}
    ref={selected === row ? current : undefined} onClick={() => onChoose(row.id)}>
    <Icon name="circuit" /><span><strong>{row.name}</strong><small>{row.library}</small></span>
  </button>);
}

export function Pages({ saved, models, offset, builtIn, onPage }: {
  saved: number; models: number; offset: number; builtIn: number; onPage: (offset: number) => void;
})
{
  // The two catalogues each return at most 100 results per request.
  // Built-in components appear once, on the first page.
  const through = (n: number) => builtIn + Math.min(saved, n) + Math.min(models, n);
  return <div className="model-pages">
    <button aria-label="Previous components" disabled={!offset} onClick={() => onPage(offset-pageSize)}>‹</button>
    <span role="status">{offset ? through(offset)+1 : 1}–{through(offset+pageSize)} of {builtIn+saved+models}</span>
    <button aria-label="Next components" disabled={offset+pageSize >= Math.max(saved, models)} onClick={() => onPage(offset+pageSize)}>›</button>
  </div>;
}
