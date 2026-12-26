import { useEffect, useState } from "react";
import * as bridge from "./bridge";
import { Icon } from "./Icon";
import { SymbolBody, SymbolPreview } from "./Symbol";
import mainReference from "./reference/runtime-ui.json" with { type: "json" };
import { palette } from "./types";
import { draftPlacementReason, paletteViewBox } from "./draftSymbols";
import type { CataloguePage, ComponentEntry, ComponentGroup, Kind, LibrarySnapshot, ModelEntry, ModelPreview, Tool } from "./types";

const icons = import.meta.glob("../../../glyph/components/*.svg", { eager: true, query: "?url&no-inline", import: "default" }) as Record<string, string>;
const emptyPage: CataloguePage = { total: 0, offset: 0, limit: 100, entries: [] };
const draftMeters = palette.filter(item => item.measurement);
const nativeGenerators: ComponentEntry[] = [
  { id: "id_component_voltage_generator", kind: "VG", name: "Voltage generator", category: null },
  { id: "id_component_current_generator", kind: "IG", name: "Current generator", category: null },
];
const instruments: ComponentGroup = {
  id: "instruments", name: "Instruments",
  entries: draftMeters.map(({ kind, name }) => ({ id: `basic-${kind}`, name, kind, category: null })),
};
const fallback: ComponentGroup[] = mainReference.componentGroups.map((name, index) => ({
  id: `reference-${index}`, name, entries: (index === 0 ? palette.filter(item => !item.measurement) : [])
    .map((item) => ({ id: `basic-${item.kind}`, name: item.name, kind: item.kind, category: null })),
}));
function description(kind: Kind)
{
  if (kind === "VG" || kind === "IG") { return "Unit step · 1 " + (kind === "VG" ? "V" : "A"); }
  const item = palette.find(part => part.kind === kind);
  return item?.measurement || item?.value || (kind === "D" ? "Model required" : "Reference node");
}

export function ComponentBrowser({ editable, tool, onChoose, onChooseModel, onChooseComponent, nativeDocument, visible, initial, symbolRevision }: { editable: boolean; tool: Tool; onChoose: (kind: Kind | "select") => void; onChooseModel: (id: number, name: string) => void; onChooseComponent: (id: string, name: string) => void; nativeDocument: boolean; visible: boolean; initial?: LibrarySnapshot; symbolRevision: number })
{
  const [library, setLibrary] = useState<LibrarySnapshot>(initial ?? bridge.emptyLibrary);
  const [groupId, setGroupId] = useState("");
  const [mode, setMode] = useState("components");
  const [text, setText] = useState("");
  const [category, setCategory] = useState("");
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState(emptyPage);
  const [model, setModel] = useState<ModelEntry | null>(null);
  const [component, setComponent] = useState<ComponentEntry | null>(null);
  const [family, setFamily] = useState<ComponentEntry | null>(null);
  const [loading, setLoading] = useState(false);
  const [previewResult, setPreviewResult] = useState<{ id: number; data: ModelPreview } | null>(null);
  const [previewBusy, setPreviewBusy] = useState(false);
  const [previewError, setPreviewError] = useState("");
  const [error, setError] = useState("");
  const [componentResult, setComponentResult] = useState<{ id: string; data: ModelPreview } | null>(null);
  const componentPreview = componentResult?.id === component?.id ? componentResult?.data : null;
  const nativePlacement = nativeDocument && !!component?.nativeKind;
  const [componentBusy, setComponentBusy] = useState(false);
  const [componentError, setComponentError] = useState("");
  useEffect(() =>
  {
    let current = true;
    setComponentResult(null); setComponentError("");
    if (!component || component.kind || component.category || mode !== "components") { setComponentBusy(false); return; }
    setComponentBusy(true);
    if (!component.key) { setComponentBusy(false); return; }
    void bridge.previewComponent(component.key).then((result) =>
    {
      if (current)
      {
        if (!result?.symbol?.available) { throw new Error(`${component.name}: symbol unavailable.`); }
        setComponentResult({ id: component.id, data: result });
      }
    }).catch((reason) => { if (current) { setComponentError(String(reason)); } })
      .finally(() => { if (current) { setComponentBusy(false); } });
    return () => { current = false; };
  }, [component, mode, nativeDocument, symbolRevision]);
  useEffect(() =>
  {
    let current = true;
    if (initial) { return; }
    void bridge.readLibrary().then((result) => { if (current) { setLibrary(result); } })
      .catch((reason) => { if (current) { setError(String(reason)); } });
    return () => { current = false; };
  }, []);
  useEffect(() =>
  {
    if (mode !== "models" || !bridge.native || !library.installed) { return; }
    let current = true;
    setLoading(true); setError(""); setModel(null);
    const timer = window.setTimeout(() =>
    {
      void bridge.searchCatalogue({ text, category, offset }).then((result) =>
      {
        if (current) { setPage(result); }
      }).catch((reason) => { if (current) { setPage(emptyPage); setError(String(reason)); } })
        .finally(() => { if (current) { setLoading(false); } });
    }, 150);
    return () => { current = false; window.clearTimeout(timer); };
  }, [mode, text, category, offset, library.installed]);
  useEffect(() =>
  {
    let current = true;
    setPreviewResult(null); setPreviewError("");
    if (!model || model.reason) { setPreviewBusy(false); return; }
    setPreviewBusy(true);
    void bridge.previewModel(model.id).then((result) => { if (current) { setPreviewResult({ id: model.id, data: result }); } })
      .catch((reason) => { if (current) { setPreviewError(String(reason)); } })
      .finally(() => { if (current) { setPreviewBusy(false); } });
    return () => { current = false; };
  }, [model, symbolRevision]);
  const preview = previewResult?.id === model?.id ? previewResult?.data : null;
  const registry = library.groups.length ? library.groups.map((group, index) => ({
    ...group, name: library.groups.length === mainReference.componentGroups.length ? mainReference.componentGroups[index] : group.name,
  })) : fallback.filter(group => group.name !== "Meters").map(group =>
    nativeDocument && group.name === "Sources" ? { ...group, entries: nativeGenerators } : group);
  const groups = [registry[0], instruments, ...registry.slice(1)];
  const group = groups.find((item) => item.id === groupId) ?? groups[0];
  const entries = group.entries.filter((item) =>
  {
    const measurement = draftMeters.find(meter => meter.kind === item.kind)?.measurement;
    return `${item.name} ${item.id} ${item.kind ?? ""} ${measurement ?? ""}`.toLowerCase().includes(text.toLowerCase());
  });
  function choose(entry: ComponentEntry)
  {
    setFamily(entry.variants?.length ? entry : null);
    setComponent(entry.variants?.[0] ?? entry);
    onChoose(entry.kind && !entry.category && editable && !draftPlacementReason(entry.kind, nativeDocument) ? entry.kind : "select");
    if (entry.category)
    {
      setCategory(entry.category); setText(""); setOffset(0); setMode("models");
    }
  }
  return <aside className="library island" aria-label="Component library panel" hidden={!visible}>
    <div className="panel-heading"><strong>Components</strong><span className="subtle">{mode === "models" ? library.totalModels : group.entries.length}</span></div>
    <div className="library-modes" role="tablist" aria-label="Component sources">
      <button role="tab" aria-selected={mode === "components"} onClick={() => { onChoose("select"); setMode("components"); }}>Components</button>
      <button role="tab" aria-selected={mode === "models"} onClick={() => { onChoose("select"); setMode("models"); setOffset(0); }}>Installed models</button>
    </div>
    <div className="search-field"><Icon name="search" /><input aria-label="Find components" placeholder="Find a component…" maxLength={256} value={text}
      onChange={(event) => { onChoose("select"); setText(event.target.value); setOffset(0); }} /></div>
    {mode === "components" ? <>
      <label className="library-filter">Group<select aria-label="Component group" value={group.id} onChange={(event) => { onChoose("select"); setGroupId(event.target.value); setComponent(null); }}>
        {groups.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
      </select></label>
      <div className="palette">
        {entries.map((item) => <button key={item.id} data-component-id={item.id} aria-pressed={item.kind ? tool === item.kind : component?.id === item.id || family?.id === item.id}
          disabled={!!item.kind && (!editable || !!draftPlacementReason(item.kind, nativeDocument))}
          title={item.kind ? draftPlacementReason(item.kind, nativeDocument) : undefined} onClick={() => choose(item)}>
          {icons[`../../../glyph/components/${item.id}.svg`] ? <img className="component-icon" src={icons[`../../../glyph/components/${item.id}.svg`]} alt="" />
            : item.kind ? <svg className="component-icon" viewBox={paletteViewBox(item.kind)}><SymbolBody kind={item.kind} compact /></svg> : <Icon name="circuit" />}
          <span><strong>{item.name}</strong>{item.kind && <small>{description(item.kind)}</small>}</span>
          {item.kind && (item.kind.length === 1 || item.kind === "GND") && <kbd>{item.kind === "GND" ? "G" : item.kind}</kbd>}
        </button>)}
        {!entries.length && <p className="library-message">{text ? "No matching components in this group." : "This group has no installed components."}</p>}
      </div>
      {component && !component.kind && !component.category && <section className="model-details" aria-label="Component details"><strong>{component.name}</strong>
        {family && <label className="library-filter">Variant<select aria-label="Component variant" value={component.id} onChange={(event) =>
        {
          onChoose("select"); setComponent(family.variants?.find((entry) => entry.id === event.target.value) ?? null);
        }}>{family.variants?.map((entry) => <option key={entry.id} value={entry.id}>{entry.name}</option>)}</select></label>}
        {componentBusy && <p role="status">Loading symbol…</p>}
        {componentPreview && <div className="model-symbol-preview" aria-label="Component symbol preview" data-component-id={componentResult?.id}><SymbolPreview part={componentPreview.part} symbol={componentPreview.symbol} native={nativePlacement} /></div>}
        {componentPreview?.symbol.notices.map((notice) => <p key={notice}>{notice}</p>)}
        {componentError && <p role="alert">{componentError}</p>}
        {nativeDocument && !nativePlacement && <p>Registry component placement into native TSC is not supported yet.</p>}
        <button disabled={!editable || (nativeDocument && !nativePlacement) || componentBusy || !componentPreview || !component.key} onClick={() => { if (component.key) { onChooseComponent(component.key, component.name); } }}>Place component</button>
      </section>}
    </> : <>
      <label className="library-filter">Category<select aria-label="Model category" value={category} onChange={(event) => { onChoose("select"); setCategory(event.target.value); setOffset(0); }}>
        <option value="">All categories</option>{library.categories.map((item) => <option key={item} value={item}>{item}</option>)}
      </select></label>
      <p className="library-message" role="status">{loading ? "Searching…" : `${page.total} ${page.total === 1 ? "model" : "models"}`}</p>
      <div className="palette model-list" aria-busy={loading}>
        {!loading && page.entries.map((item) => <button key={item.id} aria-label={item.name} aria-pressed={model?.id === item.id} onClick={() => { onChoose("select"); setModel(item); }}>
          <span><strong>{item.name}</strong><small>{item.maker}</small></span>
        </button>)}
      </div>
      <div className="model-pages">
        <button aria-label="Previous models" disabled={loading || page.offset === 0} onClick={() => { onChoose("select"); setOffset(Math.max(0, page.offset - page.limit)); }}>Previous</button>
        <span>{page.total ? `${page.offset + 1}–${Math.min(page.offset + page.limit, page.total)}` : "0"}</span>
        <button aria-label="Next models" disabled={loading || page.offset + page.limit >= page.total} onClick={() => { onChoose("select"); setOffset(page.offset + page.limit); }}>Next</button>
      </div>
      {model && <section className="model-details" aria-label="Model details"><strong>{model.name}</strong>
        <dl><dt>Maker</dt><dd>{model.maker}</dd><dt>Category</dt><dd>{model.category}</dd><dt>Type</dt><dd>{model.kind}</dd><dt>Pins</dt><dd>{model.pins.join(", ") || "Not specified"}</dd></dl>
        {previewBusy && <p role="status">Loading symbol…</p>}
        {preview && <div className="model-symbol-preview" aria-label="Model symbol preview" data-model-id={previewResult?.id}><SymbolPreview part={preview.part} symbol={preview.symbol} native={false} /></div>}
        {preview?.symbol.notices.map((notice) => <p key={notice}>{notice}</p>)}
        {model.reason && <p>{model.reason}</p>}
        {previewError && <p role="alert">{previewError}</p>}
        {nativeDocument && <p>Catalogue model placement into native TSC is not supported yet.</p>}
        <button disabled={!editable || nativeDocument || previewBusy || !preview} onClick={() => onChooseModel(model.id, model.name)}>Place model</button>
      </section>}
    </>}
    {error && <p className="library-message" role="alert">{error}</p>}
    <div className="library-foot"><span className="status-dot" /> {library.installed ? "Installed component library" : "TIARA basic symbols"}
      <p>{library.installed ? "Choose a group or search installed models." : "No installed component library was found."}</p>
    </div>
  </aside>;
}
