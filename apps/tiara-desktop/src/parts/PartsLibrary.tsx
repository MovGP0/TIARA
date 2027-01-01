import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { SourceCode } from "../shared/SourceCode";
import { sourceLanguage } from "../shared/syntax";
import { PartsManagerSession } from "../wasm.ts";
import { packageBonds, symbolPlacement, symbolUnits, unitStyles,
  type FootprintChoice, type SymbolSelection } from "./symbolSelection";
import { schematicPins, visible, SymbolPreview } from "./LibraryDrawing";
import type { Detail, Page, LocalModel, LibraryChange, SavedLibrary, Row } from "./types";
import { LibraryEditor } from "./LibraryEditor";
import { LibraryExport } from "./LibraryExport";
import { FplExport } from "./FplExport";
import { implicitPins, PowerPins, validSupply } from "./PowerPins";
import type { Part } from "../types";
import { packages, PackagePads } from "./Package";
import { PadBonds } from "./PadBonds";
import { FootprintCheck } from "./FootprintCheck";
import { FootprintPreview } from "./FootprintPreview";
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

function Inspector({ id, detail, state, send }: {
  id: number; detail: Detail; state: LibraryState; send: (event: LibraryEvent) => Promise<void>;
})
{
  const { unit, style, choices, focus: focused } = state;
  const focus = focused ?? undefined;
  const { asset, links } = detail;
  const symbol = asset.kind === "symbol" ? previewFunctions(asset.data,unit,style,new Map(choices)) : null;
  const unavailable = asset.kind === "unavailableFootprint" ? asset.data : null;
  const footprint = asset.kind === "footprint" ? asset.data : null;
  const db = asset.kind === "database" ? asset.data : null;
  const source = asset.kind === "source" ? asset.data[0] : null;
  const styles = symbol?.body_styles ?? [];
  const units = symbol ? symbolUnits(symbol) : [];
  const available = symbol ? unitStyles(symbol, unit) : [];
  const fields = symbol?.fields.filter(f => f.name !== "TIARA_Bonds" && f.name !== "TIARA_PackageBonds") ?? footprint?.fields ?? [];
  const pins = symbol && symbol.pins.filter(p => visible(p,unit,style));
  type InspectionCommand = { type: "load" } | { type: "unit" | "style" | "assign"; value: string };
  const setFocus = (pin?: string) => void send({ type: "focus", value: pin ?? null });
  function inspect(command: InspectionCommand) {
    if (command.type === "load") { void send({ type: "load", value: id }); }
    else if (command.type === "assign") { void send({ type: "assign", value: command.value }); }
    else { void send({ type: command.type, value: Number(command.value) }); }
  }
  return <Rsx view="PartsInspectorView" send={inspect} snapshot={{
    name: symbol?.name ?? footprint?.name ?? unavailable?.name ?? source?.nickname ?? (db?.name || detail.library),
    db, record: detail.record, unavailable, source, units, unit, styles, style, available, geometryIssue: detail.geometryIssue,
    summary: symbol ? [symbol.include_in_bom ? "In BOM" : "Excluded from BOM", symbol.on_board ? "On board" : "Off board",
      symbol.exclude_from_sim && "Simulation excluded"].filter(Boolean).join(" · ")
      : footprint && [footprint.description, footprint.layer, footprint.tags].filter(Boolean).join(" · "),
    models: footprint?.models ?? [], links, pins, pads: footprint?.pads,
  }} slots={{
    preview: symbol ? <SymbolPreview symbol={symbol} unit={unit} style={style} iecReference={detail.iecReference} focus={focus} reset={() => setFocus(undefined)} /> : footprint &&
      <AssemblyPreview id={id} footprint={footprint} rotation={detail.geometry?.rotate}>
        <FootprintPreview footprint={footprint} geometry={detail.geometry} />
      </AssemblyPreview>,
    functions: <>
      {symbol && <PowerPins pins={implicitPins(symbol,unit,style)} />}
      {symbol && pins && <PadBonds pins={pins} bonds={symbol.bonds} />}
      {symbol && <PinFunctions key={unit + "-" + style} focus={focus} onFocusPin={setFocus} pins={schematicPins(symbol,unit,style)}
        onSelect={(pin,choice) => void send({ type: "pin", value: [pin.number, choice] })} />}
    </>,
    resources: <>
      {symbol && <FootprintCheck id={id} detail={detail} open={value => void send({ type: "command", value: { type: "open", value } })} />}
      {(symbol || footprint) && !!detail.resources?.length && <EmbeddedFiles id={id} files={detail.resources} />}
      {symbol?.simulation && <><h4>SPICE assignment</h4><Values metadata="simulation" entries={Object.entries(symbol.simulation).filter(([,v]) => v !== "")} /></>}
    </>,
    ...Object.fromEntries(footprint?.models.map((m,i) => ["model" + i, <InspectModel key={i} footprint={id} index={i} path={m.path} />]) ?? []),
    properties: fields.length > 0 && <><h4>Properties</h4><Values metadata="properties" entries={fields.map(f => [f.name, f.value])} /></>,
  }} />;
}

type LibraryCommand =
  | { type: "filter" | "query" | "package" | "modelName"; value: string }
  | { type: "open" | "page"; value: number }
  | { type: "importFile" | "importFolder" | "manual" | "wizard" | "edit" | "export" | "editFootprint"
      | "exportFootprint" | "fpl" | "removeModel" | "bind" | "check" };

type Mapping = Awaited<ReturnType<typeof partsLibrary.check>>;
type LibraryDialog = { type: "manual" | "wizard" | "editFootprint" } | { type: "fpl"; id: number }
  | { type: "editor"; library: SavedLibrary; selected: Row | null } | { type: "export"; library: SavedLibrary };
type LibraryState = {
  query: string; filter: string; offset: number; page: Page;
  selected: number | null; footprint: FootprintChoice | null; instance: number | null;
  unit: number; style: number; choices: Assignments; focus: string | null;
  model: LocalModel | null; modelName: string; mapping: Mapping; dialog: LibraryDialog | null;
  error: string; busy: boolean; exported: string | null;
};
type NativeCommand =
  | { type: "libraries"; token: number }
  | { type: "search"; token: number; delay: number; filter: string; query: string; offset: number }
  | { type: "detail" | "offset"; token: number; id: number }
  | { type: "add"; folder: boolean; source: number | null; variable: string | null }
  | { type: "bind"; id: number; unit: number; style: number; name: string }
  | { type: "check" | "export"; id: number };
type LibraryResponse = {
  state: LibraryState; labels: [string,string][]; library: SavedLibrary | null; format: string | null;
  stale: boolean; request: NativeCommand | null;
};
type LibraryEvent =
  | { type: "start" } | { type: "command"; value: LibraryCommand }
  | { type: "assign"; value: string } | { type: "focus" | "close" | "exported"; value: string | null }
  | { type: "load" | "style" | "unit"; value: number } | { type: "pin"; value: [string,number] }
  | { type: "busy"; value: boolean } | { type: "changed"; value: LibraryChange | null }
  | { type: "reveal"; value: { id: number; preferred?: SymbolSelection; scope?: SavedLibrary } }
  | { type: "applied"; value: { id: number; path?: string } }
  | { type: "libraries"; value: [number,SavedLibrary[]] } | { type: "results"; value: [number,Page] }
  | { type: "offset"; value: [number,number] } | { type: "imported"; value: number | null }
  | { type: "checked"; value: Mapping } | { type: "bound"; value: LocalModel | null }
  | { type: "failed"; value: { request: NativeCommand["type"]; token?: number; message: string } }
  | { type: "detail"; value: { token: number; units: [number,number[]][]; model: string } };

export function PartsLibrary({ draft, parts, initial, library: initialLibrary, onChanged, onClose, onPlace }: {
  parts: Part[];
  initial?: SymbolSelection;
  library?: SavedLibrary;
  onChanged?: (change?: LibraryChange) => void;
  draft: boolean; onClose: () => void; onPlace: (id: number, unit: number, style: number, name: string,
    functions: Assignments, instance?: number, model?: LocalModel, footprint?: FootprintChoice) => void;
})
{
  const [session] = useState(() => new PartsManagerSession(JSON.stringify(initialLibrary ?? null)));
  const [view, update] = useState<LibraryResponse>(() => JSON.parse(session.dispatch('{"type":"snapshot"}')));
  const active = useRef(true);
  const detail = useRef<Detail | undefined>(undefined);
  const search = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  async function send(event: LibraryEvent): Promise<void> {
    if (!active.current) { return; }
    const next: LibraryResponse = JSON.parse(session.dispatch(JSON.stringify(event)));
    update(next);
    if (!next.request) { return; }
    const request = next.request;
    try {
      if (request.type === "search") {
        clearTimeout(search.current);
        if (request.delay) {
          search.current = setTimeout(() => void find(request).catch(fail), request.delay);
          return;
        }
        await find(request);
      } else if (request.type === "libraries") {
        const items = await partsLibrary.libraries();
        await send({ type: "libraries", value: [request.token, Array.isArray(items) ? items : []] });
      } else if (request.type === "offset") {
        await send({ type: "offset", value: [request.token, await partsLibrary.offset(request.id)] });
      } else if (request.type === "detail") {
        const item = await partsLibrary.detail(request.id);
        if (!active.current || !session.current_detail(request.token)) { return; }
        detail.current = item;
        const symbol = item.asset.kind === "symbol" ? item.asset.data : undefined;
        await send({ type: "detail", value: { token: request.token, model: symbol?.simulation?.model ?? "",
          units: symbol ? symbolUnits(symbol).map(unit => [unit,unitStyles(symbol,unit)]) : [] } });
      } else if (request.type === "add") {
        const id = await partsLibrary.add(request.folder, request.source ?? undefined, request.variable ?? undefined);
        await send({ type: "imported", value: id });
      } else if (request.type === "export") {
        const { revision } = await partsLibrary.footprintDefinition(request.id);
        await send({ type: "exported", value: await partsLibrary.exportFootprint(request.id, revision) });
      } else if (request.type === "bind") {
        const selected = await partsLibrary.selectModel(request.id,request.unit,request.style,request.name);
        await send({ type: "bound", value: selected });
      } else if (request.type === "check") {
        await send({ type: "checked", value: await partsLibrary.check(request.id) });
      }
    } catch (reason) { await fail(reason); }

    function fail(reason: unknown) {
      return send({ type: "failed", value: { request: request.type,
        token: "token" in request ? request.token : undefined, message: String(reason) } });
    }
  }

  async function find({ token, query, filter, offset }: Extract<NativeCommand, {type:"search"}>) {
    if (!active.current || !session.current_search(token)) { return; }
    const result = await (filter ? partsLibrary.symbols(query,offset,filter) : partsLibrary.search(query,offset));
    await send({ type: "results", value: [token,result] });
  }
  useEffect(() => {
    void send({ type: "start" });
    return () => { active.current = false; clearTimeout(search.current); session.free(); };
  }, []);
  useEffect(() => {
    if (initial) { void send({ type: "reveal", value: { id: initial.id, preferred: initial, scope: initialLibrary } }); }
    else { void send({ type: "command", value: { type: "page", value: 0 } }); }
  }, [initial,initialLibrary]);

  const { state, library, format, labels, stale } = view;
  const { query, filter, page, offset, instance, unit, style, choices, error, exported, busy, dialog, modelName, mapping } = state;
  const model = state.model ?? undefined;
  const selected = state.selected !== null && detail.current
    ? { id: state.selected, detail: detail.current, footprint: state.footprint ?? undefined } : undefined;
  const close = (path?: string | null) => void send({ type: "close", value: path ?? null });
  const applied = (value: { id: number; path?: string }) => void send({ type: "applied", value });
  const editable = selected?.detail.editableFootprint && selected.detail.asset.kind === "footprint" ? selected.detail.asset.data : undefined;
  const symbol = selected?.detail.asset.kind === "symbol" ? selected.detail.asset.data : undefined;
  const sim = symbol?.simulation;
  const canBind = draft && !symbol?.exclude_from_sim && sim?.pins &&
    ["D","NPN","PNP","NJFET","PJFET","NMOS","PMOS","SUBCKT"].includes(sim.device) && sim.kind !== "VDMOS";
  const groups = packageBonds(selected?.detail, unit);
  const options = symbol && groups ? packages(parts, selected?.detail.library, symbol.name, groups) : undefined;
  const members = instance ? options?.get(instance) : undefined;
  const target = members && !members.has(unit) ? instance ?? undefined : undefined;
  const placementFootprint = target ? undefined : selected?.footprint;
  const { pins, stacks, stackError, supplies, validPower, mechanical, supported } = symbolPlacement(symbol, unit, style);
  const placement = symbol && { draft, empty: !symbol.pins.length, visible: symbol.pins.some(p => visible(p,unit,style)),
    mechanical, validPower: validPower && supplies.every(validSupply), supported, supplies: supplies.length, pins: pins.length,
    stacks: stacks?.size, stackError, power: symbol.power, first: pins[0]?.electrical, excluded: symbol.exclude_from_sim };
  return <><Dialog title="Library manager" className="parts-library" busy={busy} error={error} helpAvailable={false} showHelp={false}
    onCancel={onClose} onSubmit={() => {
      if (selected && symbol && draft && supported) { onPlace(selected.id, unit, style, symbol.name, [...choices], target, model, placementFootprint); }
    }}
    cancelLabel="Close" submitDisabled={!draft || !supported} submitLabel="Place on draft">
    <Rsx view="PartsLibraryView" send={(value: LibraryCommand) => void send({ type: "command", value })} snapshot={{
      libraries: labels, library, filter, query, page, offset,
      selected: selected?.id, format, exported, editable: !!editable, board: !!selected?.detail.boardFootprint, placement,
      packages: options && groups ? [...options].map(([id, units]) => [id, [...units.values()].join(", "), units.has(unit)]) : undefined,
      target, footprint: placementFootprint && (placementFootprint.kind === "selected"
        ? placementFootprint.library + ":" + placementFootprint.name : "Unassigned"),
      binding: sim && { device: sim.device ?? "", locked: !!sim.model, canBind: !!canBind, supported, modelName,
        model: model && ("family" in model ? { name: model.name, family: model.family,
          values: Object.entries(model.values).map(([name,value]) => [name, String(value)]) } : { name: model.name }) },
      mapping,
    }} slots={{
      pads: groups && <PackagePads bonds={groups} />,
      definition: model && "definition" in model && <SourceCode language="spice" className="parts-definition">{model.definition}</SourceCode>,
      inspector: selected?.detail.asset.kind === "http" ? <>
          <h3>{selected.detail.asset.data.name || selected.detail.library}</h3>
          <HttpLibrary id={selected.id} profile={selected.detail.asset.data} reveal={id => send({ type: "reveal", value: { id } })} setBusy={value => void send({ type: "busy", value })} />
        </> : selected
        ? <Inspector key={selected.id} id={selected.id} detail={selected.detail} state={state} send={send} /> : null,
    }} />
  </Dialog>
  {dialog?.type === "fpl" && <FplExport id={dialog.id} onClose={close} />}
  {dialog?.type === "manual" && <ManualFootprint onCancel={() => close()} onCreated={applied} />}
  {dialog?.type === "wizard" && <IcFootprintWizard onCancel={() => close()} onCreated={applied} />}
  {dialog?.type === "editFootprint" && editable && selected &&
    <FootprintEditor id={selected.id} footprint={editable} geometry={selected.detail.geometry}
      onCancel={() => close()} onApply={id => applied({ id })} />}
  {dialog?.type === "export" && <LibraryExport library={dialog.library} stale={stale} onClose={close} />}
  {dialog?.type === "editor" && <LibraryEditor library={dialog.library} selected={dialog.selected ?? undefined}
    onCancel={() => close()} onChange={value => { onChanged?.(value); void send({ type: "changed", value: value ?? null }); }} />}
  </>;
}
