import { useEffect, useState } from "react";
import * as bridge from "./bridge";
import { Icon } from "./Icon";
import { ToolPanel, type ToolDock } from "./docking/ToolWindows";
import { allComponents, libraryGroup, Pages, SavedPreview, SavedRows, useSymbolGroups, type ImportedProps } from "./parts/ImportedSymbols";
import { libraryLabel, type SymbolSelection } from "./parts/symbolSelection";
import { PartMetadata } from "./parts/PartMetadata";
import { SymbolBody, SymbolPreview } from "./Symbol";
import mainReference from "./reference/runtime-ui.json" with { type: "json" };
import { palette } from "./types";
import { draftPlacementReason, draftSymbols, paletteViewBox, railPalette, railSuggestions } from "./draftSymbols";
import type { CataloguePage, ComponentEntry, ComponentGroup, Kind, LibrarySnapshot, ModelEntry, ModelPreview, Tool } from "./types";

const icons = import.meta.glob("../../../glyph/components/*.svg", { eager: true, query: "?url&no-inline", import: "default" }) as Record<string, string>;
const modelGroup = (category: string) => "model:" + category;
const emptyPage: CataloguePage = { total: 0, offset: 0, limit: 100, entries: [] };
const draftMeters = palette.filter(item => item.measurement);
const nativeGenerators: ComponentEntry[] = [
  { id: "id_component_voltage_generator", kind: "VG", name: "Voltage generator", category: null },
  { id: "id_component_current_generator", kind: "IG", name: "Current generator", category: null },
];
const nativeMeters: ComponentEntry[] = [
  { id: "id_component_speaker", kind: "Speaker", name: "Speaker", category: null },
];
const instruments: ComponentGroup = {
  id: "instruments", name: "Instruments",
  entries: draftMeters.map(({ kind, name }) => ({ id: `basic-${kind}`, name, kind, category: null })),
};
const fallback: ComponentGroup[] = mainReference.componentGroups.map((name, index) => ({
  id: `reference-${index}`, name, entries: (index === 0 ? palette.filter(item => !item.measurement && !item.group) : [])
    .map((item) => ({ id: `basic-${item.kind}`, name: item.name, kind: item.kind, category: null })),
}));
const captionKey = (name: string) => name.toLowerCase().replace(/^id_group_/, "").replace(/[^a-z0-9]/g, "");
const captions = new Map(mainReference.componentGroups.map(name => [captionKey(name), name]));

function builtInGroups(groups: ComponentGroup[], nativeDocument: boolean): ComponentGroup[]
{
  const installed = groups.filter(group => !group.imported);
  // Registries can omit, reorder and insert tabs. Group position alone
  // cannot identify the original tab or determine whether it is installed.
  const registry = installed.length ? installed.map(group => ({
    ...group, name: captions.get(captionKey(group.id)) ?? captions.get(captionKey(group.name)) ?? group.name,
  })) : fallback.filter(group => nativeDocument || group.name !== "Meters").map(group =>
    nativeDocument && group.name === "Sources" ? { ...group, entries: nativeGenerators }
      : group.name === "Meters" ? { ...group, entries: nativeMeters } : group);
  // Keep the installed row and artwork when provided, but list each
  // drawing just once, including in an All components search.
  const rails = new Map<Kind, ComponentEntry>(railPalette.map(({ kind, name }) =>
    [kind, { id: `basic-${kind}`, name, kind, category: null }]));
  const remaining = registry.map(group => ({ ...group, entries: group.entries.filter(item =>
  {
    if (!item.kind || !rails.has(item.kind)) { return true; }
    rails.set(item.kind, item);
    return false;
  }) }));
  const terminals = ["Power", "Ground"].map(name => ({
    id: `rails:${name}`, name,
    entries: railPalette.filter(entry => entry.group === name).map(entry => rails.get(entry.kind)!)
      .sort((a, b) => Number(b.kind === "GND") - Number(a.kind === "GND")),
  }));
  return [remaining[0], ...terminals, instruments, ...remaining.slice(1)];
}

function registrationLabel(group: ComponentGroup)
{
  return group.registration ? `${group.name} · ${group.registration}` : group.name;
}

function description(kind: Kind)
{
  if (kind === "VG" || kind === "IG") { return "Unit step · 1 " + (kind === "VG" ? "V" : "A"); }
  if (kind === "Speaker") { return "8 Ω · Audio off"; }
  const item = palette.find(part => part.kind === kind);
  return item?.measurement || item?.value || (kind === "D" ? "Model required" : "Reference node");
}

function BuiltInDetails({ kind, name }: { kind: Kind; name: string })
{
  const definition = draftSymbols[kind];
  const item = palette.find(part => part.kind === kind);
  const pins = definition?.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })) ?? [];
  const value = item?.value ?? "";
  const rows: [string, string][] = [["Library", "Built-in"], ["Name", name]];
  if (value) { rows.push([definition?.rail ? "Net label" : "Value", value]); }
  if (item?.measurement) { rows.push(["Measurement", item.measurement]); }
  if (pins.length) { rows.push(["Pins", pins.map(pin => pin.name).join(", ")]); }
  rows.push(["Footprint", definition?.rail || item?.measurement ? "Schematic only" : "Unassigned"]);
  return <section className="model-details" aria-label="Component details">
    <strong>{name}</strong>
    {definition && <div className="model-symbol-preview" aria-label="Component symbol preview">
      <SymbolPreview native={false} part={{ id: 0, kind, pins, value, label: "", hidden: false, locked: false,
        at: { x: 0, y: 0 }, rotation: "None", mirrored: false }} />
    </div>}
    <PartMetadata rows={rows} />
  </section>;
}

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
  const [library, setLibrary] = useState<LibrarySnapshot>(initial ?? bridge.emptyLibrary);
  const [text, setText] = useState("");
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
  const active = dock.visible && !imported.managerOpen;
  const saved = useSymbolGroups(active, groupId, text, setGroupId);
  const all = groupId === allComponents || (!groupId && saved.libraries.length > 0);
  const local = groupId.startsWith("library:");
  const models = groupId.startsWith("model:");
  const category = models ? groupId.slice("model:".length) : "";
  const hasModels = library.installed && (library.totalModels > 0 || library.categories.length > 0);
  const searchModels = active && bridge.native && hasModels && (models || all);
  const offset = saved.offset;
  useEffect(() =>
  {
    let current = true;
    setComponentResult(null); setComponentError("");
    if (!component || component.kind || component.category) { setComponentBusy(false); return; }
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
  }, [component, nativeDocument, symbolRevision]);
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
    setPage(emptyPage);
    if (!searchModels) { setLoading(false); return; }
    let current = true;
    setLoading(true); setError(""); setModel(null);
    const timer = window.setTimeout(() =>
    {
      void bridge.searchCatalogue({ text, category, offset }).then((result) =>
      {
        // The native catalogue clamps an out-of-range offset to its last
        // page. Don't repeat its entries on later saved-library pages.
        if (current) { setPage(result.offset === offset ? result : { ...result, entries: [] }); }
      }).catch((reason) => { if (current) { setPage(emptyPage); setError(String(reason)); } })
        .finally(() => { if (current) { setLoading(false); } });
    }, 150);
    return () => { current = false; window.clearTimeout(timer); };
  }, [searchModels, text, category, offset]);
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
  const builtIn = builtInGroups(library.groups, nativeDocument);
  const registrations = library.groups.filter(group => group.imported);
  const hasRegistry = registrations.length < library.groups.length;
  const groups = [...builtIn, ...registrations];
  const group = groups.find((item) => item.id === groupId) ?? groups[0];
  useEffect(() =>
  {
    if (!initial || !groupId || all || local) { return; }
    if (models ? !hasModels || (category && !library.categories.includes(category)) : group.id !== groupId)
    {
      setGroupId("");
    }
  }, [initial, groupId, all, local, models, hasModels, category, library.categories, group.id, setGroupId]);
  const source = all ? groups : local || models ? [] : [group];
  const terms = text.toLowerCase().split(/\s+/);
  const entries = source.flatMap(tab =>
  {
    const origin = tab.imported ? registrationLabel(tab) : "";
    return tab.entries.filter(item =>
    {
      const rail = railPalette.find(entry => entry.kind === item.kind);
      const aliases = item.kind === "PowerRail" ? railSuggestions.Power : item.kind === "GND" ? railSuggestions.Ground : [];
      const search = [item.name, item.semanticId ?? item.id, item.kind, item.kind && description(item.kind),
        rail?.group, ...aliases, origin, ...(item.variants ?? []).map(variant => variant.name)].join(" ").toLowerCase();
      return terms.every(term => search.includes(term));
    }).map(item => ({ item, origin, icon: icons[`../../../glyph/components/${item.semanticId ?? item.id}.svg`] }));
  });
  function clearChoice()
  {
    onChoose("select"); setComponent(null); setFamily(null); setModel(null); saved.select(undefined);
  }
  function selected(item: ComponentEntry)
  {
    if (!item.kind) { return component?.id === item.id || family?.id === item.id; }
    return tool === item.kind && (component?.kind !== tool || component.id === item.id);
  }
  function manage(initial?: SymbolSelection)
  {
    const selection = initial ?? (saved.selected && { id: saved.selected.id, unit: 1, style: 1 });
    imported.onManage(selection, saved.target, change => { clearChoice(); setText(""); saved.reload(change); });
  }
  function choose(entry: ComponentEntry)
  {
    if (entry.category)
    {
      clearChoice(); saved.reset(); setText(""); setGroupId(modelGroup(entry.category));
      return;
    }
    saved.select(undefined); setModel(null);
    setFamily(entry.variants?.length ? entry : null);
    setComponent(entry.variants?.[0] ?? entry);
    onChoose(entry.kind && editable && !draftPlacementReason(entry.kind, nativeDocument) ? entry.kind : "select");
  }
  const pending = (saved.pending && (local || all)) || (searchModels && loading);
  const modelTotal = searchModels ? page.total : 0;
  const savedTotal = saved.page?.total ?? 0;
  return <ToolPanel dock={dock} actions={<>
      {!dock.grouped && <span className="subtle">{entries.length + savedTotal + modelTotal}</span>}
      <button title="Library manager" aria-label="Library manager" disabled={!imported.available}
        onClick={() => manage()}><Icon name="library" /></button>
    </>}>
    <div className="search-field"><Icon name="search" /><input aria-label="Find components" placeholder="Find a component…" maxLength={200} value={text}
      onChange={(event) => { clearChoice(); saved.reset(); setText(event.target.value); }} /></div>
    <label className="library-filter">Group<select aria-label="Component group" value={all ? allComponents : local || models ? groupId : group.id}
      onChange={(event) => { clearChoice(); saved.reset(); setGroupId(event.target.value); }}>
      <option value={allComponents}>All components</option>
      <optgroup label="Built-in">
        {builtIn.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
      </optgroup>
      {registrations.length > 0 && <optgroup label="Imported registrations">
        {registrations.map(item => <option key={item.id} value={item.id}>{registrationLabel(item)}</option>)}
      </optgroup>}
      {hasModels && <optgroup label="Model categories">
        <option value={modelGroup("")}>All models</option>
        {library.categories.map(item => <option key={item} value={modelGroup(item)}>{item}</option>)}
      </optgroup>}
      {saved.libraries.length > 0 && <optgroup label="Libraries">
        {saved.libraries.map(item => <option key={item.name} value={libraryGroup(item.name)}>{libraryLabel(item)}</option>)}
      </optgroup>}
    </select></label>
    <div className="palette model-list" role="group" aria-label="Component results" aria-busy={pending}>
      {!saved.offset && entries.map(({ item, origin, icon }) => <button key={item.id} data-component-id={item.id} aria-pressed={selected(item)}
        disabled={!!item.category && !hasModels || !!item.kind && (!editable || !!draftPlacementReason(item.kind, nativeDocument))}
        title={item.category && !hasModels ? "No catalogue models are available." : item.kind ? draftPlacementReason(item.kind, nativeDocument) : undefined} onClick={() => choose(item)}>
        {icon ? <img className="component-icon" src={icon} alt="" />
          : item.kind ? <svg className="component-icon" viewBox={paletteViewBox(item.kind)}><SymbolBody kind={item.kind} compact /></svg> : <Icon name="circuit" />}
        <span><strong>{item.name}</strong>{item.kind && <small>{description(item.kind)}</small>}
          {all && origin && <small>{origin}</small>}</span>
        {item.kind && (item.kind.length === 1 || item.kind === "GND") && <kbd>{item.kind === "GND" ? "G" : item.kind}</kbd>}
      </button>)}
      {saved.page && <SavedRows rows={saved.page.rows} selected={saved.selected} onChoose={id => { clearChoice(); saved.select(id); }} />}
      {searchModels && !loading && page.entries.map(item => <button key={"model:" + item.id} aria-label={item.name}
        aria-pressed={model?.id === item.id} onClick={() => { clearChoice(); setModel(item); }}>
        <Icon name="circuit" /><span><strong>{item.name}</strong><small>{item.maker || item.category}</small></span>
      </button>)}
      {saved.error && <p className="library-message" role="alert">{saved.error}</p>}
      {pending && <p className="library-message" role="status">Searching…</p>}
      {!pending && !saved.error && !error && !entries.length && !savedTotal && !modelTotal &&
        <p className="library-message">{text ? "No matching components in this group." : "This group has no installed components."}</p>}
    </div>
    {!pending && (savedTotal > 0 || modelTotal > 0) && <Pages saved={savedTotal} models={modelTotal} offset={offset}
      builtIn={entries.length} onPage={next => { clearChoice(); saved.reset(next); }} />}
    {saved.selected && <SavedPreview key={saved.selected.id} id={saved.selected.id} library={saved.target}
      {...imported} onManage={manage} onCancel={() => onChoose("select")} />}
    {component?.kind && <BuiltInDetails kind={component.kind} name={component.name} />}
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
      {componentPreview && <PartMetadata rows={[
        ["Library", componentPreview.part.registry?.library || "Component registry"],
        ["Name", family?.name ?? component.name],
        ["Variant", family ? component.name : ""],
        ["Value", componentPreview.part.value],
        ["Pins", componentPreview.part.pins.map(pin => pin.name).join(", ")],
      ]} />}
    </section>}
    {model && <section className="model-details" aria-label="Model details"><strong>{model.name}</strong>
      {previewBusy && <p role="status">Loading symbol…</p>}
      {preview && <div className="model-symbol-preview" aria-label="Model symbol preview" data-model-id={previewResult?.id}><SymbolPreview part={preview.part} symbol={preview.symbol} native={false} /></div>}
      {preview?.symbol.notices.map((notice) => <p key={notice}>{notice}</p>)}
      {model.reason && <p>{model.reason}</p>}
      {previewError && <p role="alert">{previewError}</p>}
      {nativeDocument && <p>Catalogue model placement into native TSC is not supported yet.</p>}
      <button disabled={!editable || nativeDocument || previewBusy || !preview} onClick={() => onChooseModel(model.id, model.name)}>Place model</button>
      <PartMetadata rows={[["Library", preview?.part.catalogue?.catalogue || "Model catalogue"], ["Name", model.name],
        ["Manufacturer", model.maker], ["Category", model.category], ["Type", model.kind], ["Pins", model.pins.join(", ") || "Not specified"]]} />
    </section>}
    {error && <p className="library-message" role="alert">{error}</p>}
    {!local && !all && !models && <div className="library-foot"><span className="status-dot" /> {group.imported ? "Imported registration" : hasRegistry ? "Installed component library" : "TIARA basic symbols"}
      <p>{group.imported ? group.registration ?? group.name : library.installed || registrations.length ? "Choose All components to search every group." : "No installed component library was found."}</p>
    </div>}
  </ToolPanel>;
}
