import { useEffect, useLayoutEffect, useRef, useState } from "react";
import * as bridge from "./bridge";
import { Rsx } from "./instruments/Rsx";
import { Icon } from "./Icon";
import { ToolPanel, type ToolDock } from "./docking/ToolWindows";
import { libraryGroup, Pages, SavedPreview, SavedRows, useSymbolGroups, type ImportedProps } from "./parts/ImportedSymbols";
import { libraryLabel, type SymbolSelection } from "./parts/symbolSelection";
import { PartMetadata } from "./parts/PartMetadata";
import { SymbolBody, SymbolPreview } from "./Symbol";
import mainReference from "./reference/runtime-ui.json" with { type: "json" };
import { palette } from "./types";
import { ComponentBrowserSession } from "./wasm.ts";
import { draftPlacementReason, draftSymbols, paletteViewBox, railSuggestions } from "./draftSymbols";
import type { CatalogueQuery, Kind, LibrarySnapshot, ModelPreview, Part, Tool } from "./types";

const icons = Object.fromEntries(Object.entries(import.meta.glob<string>("../../../glyph/components/*.svg",
  { eager: true, query: "?url&no-inline", import: "default" })).map(([path, url]) => [path.split("/").pop()!.slice(0, -4), url]));
const kinds: Kind[] = [...palette.map(item => item.kind), "VG", "IG", "Speaker"];
const symbols = Object.fromEntries(kinds.map(kind => [`symbol:${kind}`,
  <svg className="component-icon" viewBox={paletteViewBox(kind)}><SymbolBody kind={kind} compact /></svg>]));
const reasons = Object.fromEntries(kinds.map(kind => [kind, draftPlacementReason(kind, true)]));
const definitions = JSON.stringify({ palette, symbols: draftSymbols });

type BrowserResponse = {
  view: { text: string; modelTotal: number; preview: { notices: string[] | null } };
  count: number; total: number; search: CatalogueQuery | null; revision: number;
  previewQuery: { Model: number } | { Component: string } | null;
  metadata: [string, string][]; native: boolean; basic: Pick<Part, "kind" | "value" | "pins"> | null;
  effects: {
    group: string | null; tool: Kind | "select" | null; reset: number | null; select: number | null;
    placeModel: [number, string] | null; placeComponent: [string, string] | null;
  };
};
type BrowserProps = {
  editable: boolean; tool: Tool; onChoose: (kind: Kind | "select") => void; onChooseModel: (id: number, name: string) => void;
  onChooseComponent: (id: string, name: string) => void; nativeDocument: boolean; dock: ToolDock;
  initial?: LibrarySnapshot; symbolRevision: number; imported: ImportedProps;
};

export function ComponentBrowser(props: BrowserProps)
{
  // Reload all inventory-bound previews and placement keys, retaining the group.
  const [groupId, setGroupId] = useState("");
  return <Inventory key={props.initial?.revision ?? "initial-library"} {...props} groupId={groupId} setGroupId={setGroupId} />;
}

function Inventory({ editable, tool, onChoose, onChooseModel, onChooseComponent, nativeDocument, dock, initial, symbolRevision, imported, groupId, setGroupId }:
  BrowserProps & { groupId: string; setGroupId: (value: string) => void })
{
  const [library, setLibrary] = useState(initial ?? bridge.emptyLibrary);
  const [session] = useState(() => new ComponentBrowserSession(definitions));
  const disposed = useRef(false);
  const [state, update] = useState<BrowserResponse>();
  const [drawing, setDrawing] = useState<ModelPreview>();
  const active = dock.visible && !imported.managerOpen;
  const saved = useSymbolGroups(active, groupId, state?.view.text ?? "", setGroupId);
  const savedTotal = saved.page?.total ?? 0;
  const { offset } = saved;

  function dispatch(event: unknown) {
    if (disposed.current) return;
    const next: BrowserResponse = JSON.parse(session.dispatch(JSON.stringify(event)));
    update(next);
    const { tool, group, select, reset, placeModel, placeComponent } = next.effects;
    if (tool != null) { saved.select(select ?? undefined); onChoose(tool); }
    if (reset != null) saved.reset(reset);
    if (group != null) setGroupId(group);
    if (placeModel) onChooseModel(...placeModel);
    if (placeComponent) onChooseComponent(...placeComponent);
  }
  useEffect(() => () => { disposed.current = true; session.free(); }, [session]);
  useLayoutEffect(() => {
    dispatch({ Configure: { active: active && bridge.native, group: groupId, offset, savedTotal, savedPending: saved.pending,
      libraries: saved.libraries.length, installed: library.installed, totalModels: library.totalModels,
      categories: library.categories, nativeDocument, symbolRevision } });
  }, [active, groupId, offset, savedTotal, saved.pending, saved.libraries.length, library, nativeDocument, symbolRevision]);
  useEffect(() => {
    if (initial) return;
    let current = true;
    void bridge.readLibrary().then(result => { if (current) setLibrary(result); })
      .catch(why => { if (current) dispatch({ Error: String(why) }); });
    return () => { current = false; };
  }, []);
  const search = state?.search;
  useEffect(() => {
    if (!search) return;
    let current = true;
    const timer = window.setTimeout(() => {
      void bridge.searchCatalogue(search).then(page => { if (current) dispatch({ Results: page }); })
        .catch(why => { if (current) dispatch({ Error: String(why) }); });
    }, 150);
    return () => { current = false; window.clearTimeout(timer); };
  }, [search?.text, search?.category, search?.offset]);
  useEffect(() => {
    const query = state?.previewQuery;
    setDrawing(undefined);
    if (!query) return;
    let current = true;
    const request = "Model" in query ? bridge.previewModel(query.Model) : bridge.previewComponent(query.Component);
    void request.then(data => {
      if (current) {
        dispatch({ Drawing: { part: data.part ?? {}, symbol: { available: data.symbol?.available, notices: data.symbol?.notices } } });
        setDrawing(data);
      }
    }).catch(why => { if (current) dispatch({ DrawingFailed: String(why) }); });
    return () => { current = false; };
  }, [state?.revision]);

  function manage(initial?: SymbolSelection) {
    const selection = initial ?? (saved.selected && { id: saved.selected.id, unit: 1, style: 1 });
    imported.onManage(selection, saved.target, change => { dispatch("Reload"); saved.reload(change); });
  }
  if (!state) return null;
  const { basic, count, view } = state;
  return <ToolPanel dock={dock} actions={<>
    {!dock.grouped && <span className="subtle">{state.total}</span>}
    <button title="Library manager" aria-label="Library manager" disabled={!imported.available}
      onClick={() => manage()}><Icon name="library" /></button>
  </>}>
    <Rsx view="ComponentBrowser" send={command => dispatch({ Ui: command })} snapshot={{
      ...view, inventory: { reference: mainReference.componentGroups, groups: library.groups, palette, aliases: railSuggestions,
        icons, reasons: nativeDocument ? reasons : {}, installed: library.installed, native: nativeDocument },
      editable, tool, group: groupId, hasBasic: !!basic,
      libraries: saved.libraries.map(item => [libraryGroup(item.name), libraryLabel(item)]),
      savedTotal, offset, savedError: saved.error, initial: !!initial,
    }} slots={{
      ...symbols, search: <Icon name="search" />, circuit: <Icon name="circuit" />,
      savedRows: saved.page && <SavedRows rows={saved.page.rows} selected={saved.selected}
        onChoose={id => dispatch({ Saved: id })} />,
      pages: <Pages saved={savedTotal} models={view.modelTotal} offset={offset} builtIn={count}
        onPage={next => dispatch({ Page: next })} />,
      savedPreview: saved.selected && <SavedPreview key={saved.selected.id} id={saved.selected.id} library={saved.target}
        {...imported} onManage={manage} onCancel={() => onChoose("select")} />,
      basic: basic && <SymbolPreview native={false} part={{ ...basic, id: 0, label: "", hidden: false, locked: false,
        at: { x: 0, y: 0 }, rotation: "None", mirrored: false }} />,
      preview: drawing && view.preview.notices && <SymbolPreview part={drawing.part} symbol={drawing.symbol} native={state.native} />,
      metadata: <PartMetadata rows={state.metadata} />,
    }} />
  </ToolPanel>;
}
