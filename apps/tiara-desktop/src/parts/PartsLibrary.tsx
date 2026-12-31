import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { SourceCode } from "../shared/SourceCode";
import { sourceLanguage } from "../shared/syntax";
import { libraryLabel, mechanicalHint, packageBonds, readOnlyFormat, symbolPlacement, symbolUnits, unitStyles,
  type FootprintChoice, type SymbolSelection } from "./symbolSelection";
import { schematicPins, visible, SymbolPreview } from "./LibraryDrawing";
import type { Detail, Page, Pad, LocalModel, LibraryChange, SavedLibrary, Row } from "./types";
import { LibraryEditor } from "./LibraryEditor";
import { LibraryExport } from "./LibraryExport";
import { FplExport } from "./FplExport";
import { implicitPins, PowerPins, validSupply } from "./PowerPins";
import type { Part } from "../types";
import { packages, PackagePads } from "./Package";
import { PadBonds } from "./PadBonds";
import { FootprintCheck } from "./FootprintCheck";
import { FootprintPreview } from "./FootprintPreview";
import { faceDescription } from "./footprintDrawing";
import { FootprintEditor } from "./FootprintEditor";
import { IcFootprintWizard } from "./IcFootprintWizard";
import { ManualFootprint } from "./ManualFootprintEditor";
import { EmbeddedFiles } from "./EmbeddedFiles";
import { AssemblyPreview } from "./AssemblyPreview";
import { InspectModel } from "./InspectModel";
import { PinFunctions, previewFunctions, type Assignments } from "./PinFunctions";
import { HttpLibrary } from "./HttpLibrary";
import "./parts.css";

function Values({ entries, metadata }: { entries: [string, string][]; metadata?: "simulation" | "properties" })
{
  return <dl>{entries.map(([key, value], i) => {
    const language = metadata && value && (metadata === "simulation" && key === "parameters" ? "spice" : sourceLanguage(key, value));
    return <div key={i}><dt>{key}</dt><dd>{language
      ? <SourceCode className="parts-definition" language={language} tabIndex={0}>{value}</SourceCode>
      : value || "—"}</dd></div>;
  })}</dl>;
}

const dimension = (value: number) => String(Number(value.toFixed(5)));

function padDescription(pad: Pad)
{
  const [x,y] = pad.position_mm.map(dimension);
  const drill = pad.drill_mm?.map(dimension);
  return [
    pad.kind === "thru_hole" ? "Through-hole" : pad.kind === "smd" ? "Surface-mount"
      : pad.kind === "np_thru_hole" ? "Non-plated hole" : pad.kind,
    !pad.copper_faces?.length && (pad.has_shape_overrides ? "outline unverified" : pad.shape),
    !pad.copper_faces?.length && pad.size_mm.map(dimension).join(" × ") + " mm",
    "X " + x + " mm, Y " + y + " mm", pad.angle ? dimension(pad.angle) + "°" : "",
    drill && "Drill " + (drill[0] === drill[1] ? "Ø" + drill[0] : drill.join(" × ")) + " mm",
    pad.layers.filter(layer => !pad.copper_faces?.length || !layer.endsWith(".Cu")).join(", "),
  ].filter(Boolean).join(" · ") + (pad.copper_faces?.length ? "\n" + pad.copper_faces.map(faceDescription).join("\n") : "");
}

function Inspector({ id, detail, unit, setUnit, style, setStyle, open, load, assign, choices, select }: {
  id: number;
  choices: Map<string, number>; select: (number: string, choice: number) => void;
  detail: Detail; unit: number; style: number; setStyle: (style: number) => void; setUnit: (unit: number) => void; open: (id: number) => void; load: () => void; assign: (key: string) => void;
})
{
  const [focus,setFocus] = useState<string>();
  const { asset, links } = detail;
  const symbol = asset.kind === "symbol" ? previewFunctions(asset.data,unit,style,choices) : null;
  const unavailable = asset.kind === "unavailableFootprint" ? asset.data : null;
  const footprint = asset.kind === "footprint" ? asset.data : null;
  const db = asset.kind === "database" ? asset.data : null;
  const source = asset.kind === "source" ? asset.data[0] : null;
  const styles = symbol?.body_styles ?? [];
  const units = symbol ? symbolUnits(symbol) : [];
  const available = symbol ? unitStyles(symbol, unit) : [];
  const fields = symbol?.fields.filter(f => f.name !== "TIARA_Bonds" && f.name !== "TIARA_PackageBonds") ?? footprint?.fields ?? [];
  const pins = symbol && symbol.pins.filter(p => visible(p,unit,style));
  return <>
    <h3>{symbol?.name ?? footprint?.name ?? unavailable?.name ?? source?.nickname ?? (db?.name || detail.library)}</h3>
    {db && <>
      <p>{db.description}</p>
      <p>ODBC · {db.global_keys ? "Global keys" : "Keys by sub-library"} · {db.timeout_seconds ? db.timeout_seconds + " s login timeout" : "No login timeout"}</p>
      <p>This profile is local. Load the referenced symbol libraries first. Connecting requires confirmation and imports a snapshot.</p>
      <button type="button" className="primary" onClick={load}>Connect and import…</button>
      {db.tables.map(t => <div key={t.prefix}>
        <h4>{t.prefix || t.table}</h4>
        <Values entries={[["Table",t.table], ["Part key",t.key], ["Source symbol",t.symbol]]} />
        <Values entries={t.fields.map(f => [f.field, [f.column,
          f.display.chooser && "chooser", f.display.inherit ? "inherit display" : f.display.placed && "on schematic",
          !f.display.inherit && f.display.show_name && "show name"].filter(Boolean).join(" · ")])} />
        <Values entries={([["Exclude from BOM", t.exclude_bom], ["Exclude from board", t.exclude_board], ["Exclude from simulation", t.exclude_sim]] as [string,string][]).filter(([,v]) => v)} />
      </div>)}
    </>}
    {detail.record != null && <small>TINA footprint library · Record #{detail.record}</small>}
    {unavailable && <>
      <p>{[unavailable.description, unavailable.tags].filter(Boolean).join(" · ")}</p>
      <div className="pad-result" role="status">
        <strong>Catalogue only · {unavailable.pad_count} pad {unavailable.pad_count === 1 ? "record" : "records"}</strong>
        <div>{unavailable.reason}</div>
        <small>Pad preview and comparison are unavailable for this entry.</small>
      </div>
    </>}
    {source && <>
      <Values entries={[["Format", source.plugin], ["Description", source.description], ["Options", source.options], ["Visibility", source.hidden ? "Hidden" : "Listed"]]} />
      <button type="button" className="primary" onClick={load} disabled={!source.enabled || !/^(kicad|legacy|database|http)$/i.test(source.plugin)}>{source.enabled ? "Load library" : "Disabled library"}</button>
    </>}
    {symbol && units.length > 1 && <label>Unit <select value={unit} onChange={(e) => {
      const next = Number(e.target.value);
      setFocus(undefined);
      const options = unitStyles(symbol, next);
      setStyle(options.includes(style) ? style : options[0] ?? 1);
      setUnit(next);
    }}>{units.map(n => <option key={n}>{n}</option>)}</select></label>}
    {styles.length > 1 && <label>Body style <select value={style} onChange={(e) => { setFocus(undefined); setStyle(Number(e.target.value)); }}>
      {styles.map((name,i) => <option key={i} value={i+1} disabled={!available.includes(i+1)}>{name}</option>)}
    </select></label>}
    {symbol ? <SymbolPreview symbol={symbol} unit={unit} style={style} iecReference={detail.iecReference} focus={focus} reset={() => setFocus(undefined)} /> : footprint &&
      <AssemblyPreview id={id} footprint={footprint} rotation={detail.geometry?.rotate}>
        <FootprintPreview footprint={footprint} geometry={detail.geometry} />
      </AssemblyPreview>}
    {detail.geometryIssue && <p role="alert">Limited footprint preview. {detail.geometryIssue}</p>}
    {symbol && <PowerPins pins={implicitPins(symbol,unit,style)} />}
    {symbol && pins && <PadBonds pins={pins} bonds={symbol.bonds} />}
    {symbol && <PinFunctions key={unit + "-" + style} focus={focus} onFocusPin={setFocus} pins={schematicPins(symbol,unit,style)}
      onSelect={(pin,choice) => select(pin.number,choice)} />}
    {symbol && <p>{symbol.include_in_bom ? "In BOM" : "Excluded from BOM"} · {symbol.on_board ? "On board" : "Off board"}{symbol.exclude_from_sim && " · Simulation excluded"}</p>}
    {footprint && <p>{[footprint.description, footprint.layer, footprint.tags].filter(Boolean).join(" · ")}</p>}
    {symbol && <FootprintCheck id={id} detail={detail} open={open} />}
    {(symbol || footprint) && !!detail.resources?.length && <EmbeddedFiles id={id} files={detail.resources} />}
    {symbol?.simulation && <><h4>SPICE assignment</h4><Values metadata="simulation" entries={Object.entries(symbol.simulation).filter(([,v]) => v !== "")} /></>}
    {footprint?.models.map((m,i) => <div key={i}><h4>3D model {i+1}</h4>
      <Values entries={[["File", m.path], ["Offset (mm)", m.offset_mm.join(", ")], ["Scale", m.scale.join(", ")], ["Rotation (°)", m.rotation_deg.join(", ")], ["Opacity", m.visible ? String(m.opacity) : "Hidden"]]} />
      <InspectModel footprint={id} index={i} path={m.path} />
    </div>)}
    {links.length > 0 && <h4>File references</h4>}
    {links.map(({path,status},i) =>
    {
      const variable = path.match(/^\$\{(\w+)\}/)?.[1];
      return <div key={i} className="parts-link">{path}<p>{status}</p>
        {variable && variable !== "KIPRJMOD" && <button type="button" onClick={() => assign(variable)}>Set {variable} folder…</button>}</div>;
    })}
    {fields.length > 0 && <><h4>Properties</h4><Values metadata="properties" entries={fields.map(f => [f.name, f.value])} /></>}
    {pins && <><h4>Pins ({pins.length})</h4><Values entries={pins.map(p => [p.number, [p.name,p.electrical,p.shape,p.hidden ? "hidden" : "",p.position_nm.map(v => v/1000000).join(", ") + " mm"].filter(Boolean).join(" · ")])} /></>}
    {footprint && <><h4>Pads ({footprint.pads.length})</h4><Values entries={footprint.pads.map(p => [p.number || "Unnumbered", padDescription(p)])} /></>}
  </>;
}

export function PartsLibrary({ draft, parts, initial, library: initialLibrary, onChanged, onClose, onPlace }: {
  parts: Part[];
  initial?: SymbolSelection;
  library?: SavedLibrary;
  onChanged?: (change?: LibraryChange) => void;
  draft: boolean; onClose: () => void; onPlace: (id: number, unit: number, style: number, name: string,
    functions: Assignments, instance?: number, model?: LocalModel, footprint?: FootprintChoice) => void;
})
{
  const [model, setModel] = useState<LocalModel>();
  const [modelName, setModelName] = useState("");
  const [style, setStyle] = useState(1);
  const [choices,setChoices] = useState(new Map<string,number>());
  function select(number: string, choice: number)
  {
    const next = new Map(choices);
    if (choice) { next.set(number,choice); }
    else { next.delete(number); }
    setChoices(next);
  }
  function changeStyle(value: number)
  {
    setChoices(new Map());
    setStyle(value);
    setModel(undefined);
  }
  const [query, setQuery] = useState("");
  const [offset, setOffset] = useState(0);
  const [revision, setRevision] = useState(0);
  const [libraries, setLibraries] = useState<SavedLibrary[]>(initialLibrary ? [initialLibrary] : []);
  const [filter, setFilter] = useState(initialLibrary?.name ?? "");
  const [editor, setEditor] = useState<{ library: SavedLibrary; selected?: Row }>();
  const [editingFootprint, setEditingFootprint] = useState(false);
  const [fpl, setFpl] = useState<number>();
  const [creatingFootprint, setCreatingFootprint] = useState<"ic"|"manual">();
  const [exporting, setExporting] = useState<SavedLibrary>();
  const [exported, setExported] = useState<string | null>(null);
  const latestLibraries = useRef(0);
  const [page, setPage] = useState<Page>({ rows: [], total: 0 });
  const [selected, setSelected] = useState<{ id: number; detail: Detail; footprint?: FootprintChoice }>();
  const [unit, setUnit] = useState(1);
  const [instance, setInstance] = useState<number>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const latestSearch = useRef(0);
  const latest = useRef(0);
  const [mapping, setMapping] = useState<Awaited<ReturnType<typeof partsLibrary.check>>>(null);

  async function refreshLibraries()
  {
    const request = ++latestLibraries.current;
    const result = await partsLibrary.libraries();
    const items = Array.isArray(result) ? result : [];
    if (request === latestLibraries.current) { setLibraries(items); }
    return items;
  }

  useEffect(() =>
  {
    void refreshLibraries().catch(why => setError(String(why)));
    return () => { latestLibraries.current++; };
  }, []);

  async function selectModel(id: number)
  {
    setBusy(true); setError("");
    try
    {
      const choice = await partsLibrary.selectModel(id, unit, style, modelName);
      if (choice) { setModel(choice); }
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  async function checkModel(id: number)
  {
    setBusy(true); setError(""); setMapping(null);
    try { setMapping(await partsLibrary.check(id)); }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  useEffect(() =>
  {
    const request = ++latestSearch.current;
    const timer = setTimeout(() => {
      if (request !== latestSearch.current) { return; }
      const results = filter ? partsLibrary.symbols(query, offset, filter) : partsLibrary.search(query, offset);
      results.then(result => { if (request === latestSearch.current) { setPage(result); } })
        .catch(why => { if (request === latestSearch.current) { setError(String(why)); } });
    }, query ? 100 : 0);
    return () => { latestSearch.current++; clearTimeout(timer); };
  }, [query, offset, revision, filter]);

  function changePage(next: number)
  {
    latest.current++; setSelected(undefined); setOffset(next); setExported(null);
  }

  async function open(id: number, preferred?: SymbolSelection)
  {
    setMapping(null);
    const request = ++latest.current;
    setError(""); setSelected(undefined); setExported(null);
    try
    {
      const detail = await partsLibrary.detail(id);
      if (request !== latest.current) { return; }
      const symbol = detail.asset.kind === "symbol" ? detail.asset.data : undefined;
      const units = symbol ? symbolUnits(symbol) : [1];
      const first = preferred && units.includes(preferred.unit) ? preferred.unit : units[0];
      const styles = symbol ? unitStyles(symbol, first) : [];
      changeStyle(preferred && styles.includes(preferred.style) ? preferred.style : styles[0] ?? 1);
      setModelName(symbol?.simulation?.model ?? "");
      setUnit(first);
      setInstance(undefined);
      setSelected({ id, detail, footprint: preferred?.footprint });
    }
    catch (why) { if (request === latest.current) { setError(String(why)); } }
  }

  async function reveal(first: number, preferred?: SymbolSelection, scope?: SavedLibrary)
  {
    const request = ++latestSearch.current;
    // Imported database IDs are stable keys, independent of their position
    // after session entries and other saved libraries.
    const position = scope ? first - scope.revision : first >= 1_000_000 ? await partsLibrary.offset(first) : first;
    if (request !== latestSearch.current) { return; }
    const start = Math.floor(position / 100) * 100;
    const results = scope ? await partsLibrary.symbols("", start, scope.name) : await partsLibrary.search("", start);
    if (request !== latestSearch.current) { return; }
    setFilter(scope?.name ?? ""); setQuery(""); setOffset(start); setPage(results);
    await open(first, preferred);
  }

  useEffect(() =>
  {
    if (!initial) { return; }
    setBusy(true);
    void reveal(initial.id, initial, initialLibrary).catch(why => setError(String(why))).finally(() => setBusy(false));
  }, [initial, initialLibrary]);

  async function changed(result?: LibraryChange)
  {
    setEditor(undefined); setBusy(true); setError("");
    latestSearch.current++; latest.current++; setSelected(undefined); setPage({ rows: [], total: 0 });
    onChanged?.(result);
    try
    {
      const items = await refreshLibraries();
      const scope = items.find(item => item.name === result?.name);
      if (result?.id !== undefined && scope) { await reveal(result.id, undefined, scope); }
      else { setQuery(""); setOffset(0); setFilter(scope?.name ?? ""); setRevision(n => n+1); }
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  async function add(folder: boolean, source?: number, variable?: string)
  {
    setBusy(true); setError(""); setExported(null);
    try
    {
      const first = await partsLibrary.add(folder, source, variable);
      if (first !== null)
      {
        latest.current++; setSelected(undefined); setPage({ rows: [], total: 0 });
        const items = await refreshLibraries();
        await reveal(first, undefined, items.find(item => first >= item.revision && first < item.revision + item.count));
      }
      else if (variable && selected) { await open(selected.id); }
    }
    catch (why)
    {
      // Some libraries may already have been replaced before a later file
      // in the folder failed. Never place or preview an old selection.
      if (folder && !variable)
      {
        changePage(0);
        setFilter("");
        void refreshLibraries().catch(reason => setError(String(why) + " " + String(reason)));
        setPage({ rows: [], total: 0 });
        setRevision(n => n+1);
      }
      setError(String(why));
    }
    finally { setBusy(false); }
  }

  async function appliedFootprint(id: number, path?: string)
  {
    setEditingFootprint(false); setCreatingFootprint(undefined); setBusy(true); setError(""); setSelected(undefined);
    try { await reveal(id); }
    catch (why) { setError(String(why)); }
    finally { setExported(path ?? null); setBusy(false); }
  }

  async function exportFootprint(id: number)
  {
    setBusy(true); setError(""); setExported(null);
    try
    {
      const { revision } = await partsLibrary.footprintDefinition(id);
      setExported(await partsLibrary.exportFootprint(id, revision));
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  const editable = selected?.detail.editableFootprint && selected.detail.asset.kind === "footprint" ? selected.detail.asset.data : undefined;
  const symbol = selected?.detail.asset.kind === "symbol" ? selected.detail.asset.data : undefined;
  const row = page.rows.find(item => item.id === selected?.id);
  const library = libraries.find(item => item.name === filter || (!filter && selected
    && selected.id >= item.revision && selected.id < item.revision + item.count));
  const format = readOnlyFormat(library);
  const sim = symbol?.simulation;
  const canBind = draft && !symbol?.exclude_from_sim && sim?.pins &&
    ["D","NPN","PNP","NJFET","PJFET","NMOS","PMOS","SUBCKT"].includes(sim.device) && sim.kind !== "VDMOS";
  const groups = packageBonds(selected?.detail, unit);
  const options = symbol && groups ? packages(parts, selected?.detail.library, symbol.name, groups) : undefined;
  const members = instance ? options?.get(instance) : undefined;
  const target = members && !members.has(unit) ? instance : undefined;
  const placementFootprint = target ? undefined : selected?.footprint;
  const { pins, stacks, stackError, supplies, validPower, mechanical, supported } = symbolPlacement(symbol, unit, style);
  return <><Dialog title="Library manager" className="parts-library" busy={busy} error={error} helpAvailable={false} showHelp={false}
    onCancel={onClose} onSubmit={() => {
      if (selected && symbol && draft && supported) { onPlace(selected.id, unit, style, symbol.name, [...choices], target, model, placementFootprint); }
    }}
    cancelLabel="Close" submitDisabled={!draft || !supported} submitLabel="Place on draft">
    <div className="parts-actions library-management">
      <label>Library<select aria-label="Library" value={filter} onChange={event => {
        setError(""); setFilter(event.target.value); changePage(0); setPage({ rows: [], total: 0 });
      }}>
        <option value="">All libraries</option>
        {libraries.map(item => <option key={item.name} value={item.name}>{libraryLabel(item)}</option>)}
      </select></label>
      <button type="button" onClick={() => void add(false)}>Import file…</button>
      <button type="button" onClick={() => void add(true)}>Import folder…</button>
      <button type="button" onClick={() => setCreatingFootprint("manual")}>New footprint…</button>
      <button type="button" onClick={() => setCreatingFootprint("ic")}>IC Footprint Wizard…</button>
      {!editable && <>
        <button type="button" disabled={!library} onClick={() => {
          if (library) { setExported(null); setEditor({ library, selected: row?.library === library.name ? row : undefined }); }
        }}>{format ? "Remove library…" : "Edit library…"}</button>
        <button type="button" disabled={!library} onClick={() => { setError(""); setExported(null); setExporting(library); }}>Export…</button>
      </>}
    </div>
    <div className="parts-actions library-search">
      <input type="search" aria-label="Search parts" placeholder="Search by name, library or property" maxLength={200} value={query} onChange={e => { setQuery(e.target.value); changePage(0); }} />
      <span>{library ? `${library.name} · ${library.count} ${library.count === 1 ? "symbol" : "symbols"}${library.edited ? " · Edited locally" : ""}`
        : editable ? selected?.detail.boardFootprint ? "Board footprint" : "Library footprint"
        : "Select a saved library or symbol to edit or export."}</span>
      {editable && selected && <>
        <button type="button" onClick={() => setEditingFootprint(true)}>Edit footprint…</button>
        <button type="button" onClick={() => void exportFootprint(selected.id)}>{selected.detail.boardFootprint ? "Export board…" : "Export footprint…"}</button>
        {!selected.detail.boardFootprint && <button type="button" onClick={() => {
          setError(""); setExported(null); setFpl(selected.id);
        }}>Add to TINA library…</button>}
      </>}
    </div>
    {exported && <p className="parts-hint" role="status">Exported to {exported}</p>}
    {editable && <p className="parts-hint">{selected?.detail.boardFootprint
      ? "Export board saves a copy with all applied footprint edits. Moving footprints does not reroute tracks."
      : "Edits stay in this session. Export a .kicad_mod copy to keep them."}</p>}
    {format && <p className="parts-hint">Read-only {format} library. Export in the original .{library?.format} format or convert to KiCad and import the copy for editing.
      {(library?.format === "schlib" || library?.format === "intlib") && " Only the original file preserves native models and footprints."}</p>}
    {symbol && <p className="parts-hint">{library?.format === "tld" && !symbol.pins.length ? "No matching DDB symbol. This record is searchable but cannot be placed. Import the referenced DDB file first, then import this TLD again."
      : !mechanical && !symbol.pins.some(p => visible(p,unit,style)) ? "Preview only. This drawing has no electrical pins."
      : !draft ? "Open a TIARA draft to place parts."
      : mechanical ? mechanicalHint
      : !validPower || !supplies.every(validSupply) ? "Cannot safely identify the hidden supply or power symbol."
      : supported && symbol.power && pins[0].electrical === "power_out" ? "This power flag marks a driver. It does not join separate wires."
      : supported && symbol.power ? "This power symbol joins scalar wires by its editable value."
      : supported && supplies.length ? "Hidden power inputs connect by name. Check their pad numbers and supply names below."
      : stackError ? stackError
      : supported && stacks && stacks.size < pins.length ? `${pins.length} physical pins share ${stacks.size} connection ${stacks.size === 1 ? "point" : "points"}. A wire connects every pad in its stack.`
      : supported && symbol.exclude_from_sim ? "This part is excluded from simulation."
      : supported && model ? `Simulation will use ${model.name} from this draft. No file is needed after placement.`
      : supported && symbol.simulation ? "Simulation checks the assigned device, pin map and parameters. External model files stay closed."
      : supported ? "Placement keeps this body and its pin positions. Simulation requires an explicit SPICE assignment."
      : "Placement needs 1–512 uniquely numbered pins and a visible lead at each connection."}</p>}
    <div className="parts-grid">
      <div className="parts-index">
        <nav aria-label="Library results">{page.rows.map(row => <button type="button" key={row.id} aria-pressed={selected?.id === row.id} onClick={() => void open(row.id)}>
          <strong>{row.name}</strong><small>{row.library} · {row.unavailable ? "catalogue only" : row.kind}{row.record != null && " · #" + row.record}</small></button>)}</nav>
        <div className="parts-actions">
          <button type="button" aria-label="Previous results" disabled={!offset} onClick={() => changePage(offset-100)}>‹</button>
          <span>{page.total ? (offset+1) + "–" + (offset+page.rows.length) + " of " + page.total : "No results"}</span>
          <button type="button" aria-label="Next results" disabled={offset+100>=page.total} onClick={() => changePage(offset+100)}>›</button>
        </div>
      </div>
      <section key={selected?.id}>
        {options && groups && <>
          <label>Package <select value={target ?? ""} onChange={e => setInstance(Number(e.target.value) || undefined)}>
            <option value="">New package</option>
            {[...options].map(([id, units]) => <option key={id} value={id} disabled={units.has(unit)}>
              #{id} · {[...units.values()].join(", ")}{units.has(unit) ? " · unit already placed" : ""}
            </option>)}
          </select></label>
          <PackagePads bonds={groups} />
        </>}
        {target ? <p>This unit inherits the footprint of package #{target}.</p>
          : placementFootprint && <p>Placement footprint · {placementFootprint.kind === "selected"
            ? placementFootprint.library + ":" + placementFootprint.name : "Unassigned"}</p>}
        {selected && supported && canBind && <div className="parts-link">
          {model ? <>
            <div className="parts-actions">
              <strong>Selected model · {model.name} ({"family" in model ? model.family : "SUBCKT"})</strong>
              <button type="button" onClick={() => setModel(undefined)}>Remove model</button>
            </div>
            {"definition" in model ? <details>
              <summary>Subcircuit definitions saved in the draft</summary>
              <SourceCode language="spice" className="parts-definition">{model.definition}</SourceCode>
            </details> : <>
              <p>The draft will store the model values. Symbol parameters take precedence.</p>
              <details><summary>File parameters ({Object.keys(model.values).length})</summary>
                <Values entries={Object.entries(model.values).map(([name,value]) => [name, String(value)])} />
              </details>
            </>}
          </> : <>
            <div className="parts-actions">
              <input aria-label="SPICE model name" readOnly={!!sim.model} maxLength={256} placeholder={sim.device === "SUBCKT" ? "Subcircuit name" : "Model name for multi-model files"}
                value={modelName} onChange={e => setModelName(e.target.value)}
                onKeyDown={e => { if (e.key === "Enter") { e.preventDefault(); void selectModel(selected.id); } }} />
              <button type="button" onClick={() => void selectModel(selected.id)}>Bind local model…</button>
            </div>
            <p>{sim.device === "SUBCKT" ? "Choose a .SUBCKT file to copy the selected definition and its dependencies into this placement." : "Choose a .MODEL file to copy numeric values into this placement."}</p>
          </>}
        </div>}
        {selected && sim && (!canBind || sim.device === "SUBCKT") &&
          <button type="button" onClick={() => void checkModel(selected.id)}>Check SPICE subcircuit…</button>}
        {selected && mapping && <>
          <h4>{mapping.name} · terminal order</h4>
          <Values entries={mapping.terminals.map(([terminal,pin]) => [terminal,"Pin " + pin])} />
          {!!mapping.optionalTerminals?.length && <>
            <h4>Optional terminal defaults</h4>
            <Values entries={mapping.optionalTerminals} />
          </>}
          {mapping.defaults && <p>Parameters <code>{mapping.defaults}</code></p>}
        </>}
        {selected?.detail.asset.kind === "http" ? <>
          <h3>{selected.detail.asset.data.name || selected.detail.library}</h3>
          <HttpLibrary id={selected.id} profile={selected.detail.asset.data} reveal={reveal} setBusy={setBusy} />
        </> : selected
        ? <Inspector id={selected.id} style={style} setStyle={changeStyle} choices={choices} select={select} detail={selected.detail} unit={unit} setUnit={n => { setUnit(n); setInstance(undefined); setModel(undefined); }} open={id => void open(id)} load={() => void add(false,selected.id)} assign={key => void add(true,undefined,key)} />
        : <><h3>KiCad libraries</h3>
          <p>Import a .kicad_sym file or .kicad_symdir folder. For library tables, choose All files.</p>
          <p>For legacy symbols, select the .lib file or its matching .dcm documentation file. Keep both in the same folder. TIARA converts the symbols for editing and .kicad_sym export.</p>
          <p>Use New Macro Wizard for SPICE .lib models.</p>
          <p>Open a .kicad_mod file, .pretty folder or .kicad_pcb board to edit footprints and export a copy. Open a legacy .mod library to inspect and compare footprints for this session.</p>
          <p>Open .kicad_dbl and .kicad_httplib profiles offline. Review the settings before connecting.</p>
          <h4>Altium and TINA</h4>
          <p>Altium .SchLib and .IntLib files supply schematic symbols only. Export the original file to keep native models and footprints.</p>
          <p>Import the referenced DDB files before the TLD catalogue to resolve TINA symbols. Unresolved records remain searchable. Open a TINA footprint library (.fpl) to inspect footprints.</p>
          <details><summary>Editing, refreshing and exporting</summary>
            <p>KiCad symbols stay on this computer. Reimport the same source to refresh it. Export local edits and remove the saved library before reimporting its original file.</p>
            <p>Convert Altium or TINA symbols to KiCad for editing. Export KiCad symbols to Altium SchLib or TINA DDB. Review conversion warnings before saving.</p>
          </details></>}</section>
    </div>
  </Dialog>
  {fpl!==undefined && <FplExport id={fpl} onClose={path=>{ setFpl(undefined); setExported(path??null); }}/>}
  {creatingFootprint==="manual" && <ManualFootprint onCancel={() => setCreatingFootprint(undefined)}
    onCreated={({ id, path }) => void appliedFootprint(id, path)} />}
  {creatingFootprint==="ic" && <IcFootprintWizard onCancel={() => setCreatingFootprint(undefined)}
    onCreated={({ id, path }) => void appliedFootprint(id, path)} />}
  {editingFootprint && editable && selected && <FootprintEditor id={selected.id} footprint={editable} geometry={selected.detail.geometry}
    onCancel={() => setEditingFootprint(false)} onApply={id => void appliedFootprint(id)} />}
  {exporting && <LibraryExport library={exporting} stale={!libraries.some(item => item.name === exporting.name && item.revision === exporting.revision)}
    onClose={path => { setExporting(undefined); setExported(path ?? null); }} />}
  {editor && <LibraryEditor {...editor} onCancel={() => setEditor(undefined)} onChange={result => void changed(result)} />}</>;
}
