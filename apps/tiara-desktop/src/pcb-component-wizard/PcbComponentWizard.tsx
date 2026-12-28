import { useEffect, useRef, useState } from "react";
import { partsLibrary, savePcbComponent } from "../bridge";
import { SymbolPreview } from "../parts/LibraryDrawing";
import type { FootprintComparison, Row, SavedLibrary, SymbolPart } from "../parts/types";
import { Dialog } from "../shared/Dialog";
import { PartPicker } from "./PartPicker";
import "./wizard.css";

function invalidName(text: string)
{
  return text.trim() !== text || text.length > 128 || /[^\x20-\x7e]|^[!$]|\.$|[\[\],;%/\\:*?"<>|]/.test(text);
}

function shapeIssue(symbol: SymbolPart)
{
  const warning = symbol.fields.find(f => f.name === "TINA Preview")?.value;
  if (warning) { return warning + " Choose a fully displayable shape."; }
  if (!symbol.pins.length) { return "This shape has no contacts."; }
  const names = new Set<string>();
  for (const pin of symbol.pins)
  {
    const name = pin.name.toLowerCase();
    if (!name || name !== name.trim() || /[^\x20-\x7e]/.test(name) || names.has(name))
    {
      return "Every contact needs a distinct, nonempty ASCII name.";
    }
    names.add(name);
  }
  return "";
}

function Match({ result }: { result: FootprintComparison })
{
  const { check } = result;
  if (!check.mapping?.length)
  {
    return <p role="alert">No complete pin mapping.
      {!!check.missing.length && " Missing pads: " + check.missing.join(", ") + "."}
      {!!check.extra.length && " Extra pads: " + check.extra.join(", ") + "."}
      {!!check.ambiguous.length && " Ambiguous pins: " + check.ambiguous.join(", ") + "."}
    </p>;
  }
  return <div role="status" className="pcw-match">
    <strong>Pin and pad numbers match</strong>
    <div>{result.library}:{result.name}</div>
    <small>{check.pin_numbers} pin numbers · {check.copper_numbers} copper pad numbers</small>
  </div>;
}

export function PcbComponentWizard({ onChanged, onClose }: {
  onChanged: () => void;
  onClose: (notice?: string) => void;
})
{
  const [libraries, setLibraries] = useState<SavedLibrary[]>();
  const [source, setSource] = useState("");
  const [shape, setShape] = useState<Row>();
  const [symbol, setSymbol] = useState<SymbolPart>();
  const [name, setName] = useState("");
  const [destination, setDestination] = useState("");
  const [newGroup, setNewGroup] = useState("");
  const [assign, setAssign] = useState(false);
  const [footprint, setFootprint] = useState<Row>();
  const [match, setMatch] = useState<FootprintComparison>();
  const [appendRegistry, setAppendRegistry] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [shapeError, setShapeError] = useState("");
  const [matchError, setMatchError] = useState("");
  const [imports, setImports] = useState(0);
  const lock = useRef(false);

  useEffect(() =>
  {
    let current = true;
    void partsLibrary.libraries().then(items =>
    {
      if (current) { setLibraries(items); }
    }).catch(why => { if (current) { setLibraries([]); setError(String(why)); } });
    return () => { current = false; };
  }, []);

  const available = libraries ?? [];
  const ddb = available.filter(item => item.format === "ddb");
  const library = ddb.find(item => item.name === source) ?? ddb[0];
  const groups = available.filter(item => !item.format || item.format === "kicad_sym");
  const existing = groups.find(item => item.name === destination);
  const group = existing?.name ?? newGroup;
  const duplicate = !existing && available.some(item => item.name.toLowerCase() === group.toLowerCase());
  const nameError = invalidName(name) || invalidName(group)
    ? "Use printable ASCII names without outer spaces, path or registry separators, a leading ! or $, or a final period."
    : duplicate ? "This group already exists. Select it from the list or use a different name." : "";
  const unsupported = symbol ? shapeIssue(symbol) : "";
  const ready = !!name && !!group && !nameError && !!symbol && !unsupported && (!assign || !!match?.check.mapping?.length);

  function chooseFootprint(row?: Row)
  {
    setFootprint(row);
    setMatch(undefined);
    setMatchError("");
    setError("");
  }
  function chooseShape(row?: Row)
  {
    setShape(row);
    setSymbol(undefined);
    setShapeError("");
    chooseFootprint();
  }
  useEffect(() =>
  {
    if (!shape) { return; }
    let current = true;
    void partsLibrary.detail(shape.id).then(({asset}) =>
    {
      if (!current) { return; }
      if (asset.kind !== "symbol") { throw new Error("Choose an imported DDB symbol."); }
      setSymbol(asset.data);
    }).catch(why => { if (current) { setShapeError(String(why)); } });
    return () => { current = false; };
  }, [shape]);

  useEffect(() =>
  {
    if (!shape || !footprint || !symbol || unsupported) { return; }
    let current = true;
    void partsLibrary.compare(shape.id, footprint.id).then(result => { if (current) { setMatch(result); } })
      .catch(why => { if (current) { setMatchError(String(why)); } });
    return () => { current = false; };
  }, [shape, footprint, symbol, unsupported]);

  async function run(action: () => Promise<void>)
  {
    if (lock.current) { return; }
    lock.current = true;
    setBusy(true);
    setError("");
    try { await action(); }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setBusy(false); }
  }

  async function importFile()
  {
    const id = await partsLibrary.add(false);
    if (id === null) { return; }
    onChanged();
    let items: SavedLibrary[];
    try { items = await partsLibrary.libraries(); }
    catch (why)
    {
      chooseShape();
      setLibraries([]);
      setDestination("");
      throw why;
    }
    const imported = items.find(item => id >= item.revision && id < item.revision + item.count);
    setLibraries(items);
    setImports(count => count + 1);
    // Re-import can replace a complete generation. Never save a stale ID.
    if (imported?.format === "ddb" || !items.some(item => item.name === library?.name && item.revision === library?.revision))
    {
      chooseShape();
      setSource(imported?.format === "ddb" ? imported.name : "");
    }
    else { chooseFootprint(); }
    if (imported && imported.format !== "ddb") { setError("For shape selection, import a DDB symbol library."); }
  }

  async function save()
  {
    if (!ready || !shape || (assign && !footprint)) { return; }
    const result = await savePcbComponent({
      name, group, shape: shape.id, appendRegistry,
      ...(existing && { revision: existing.revision }),
      ...(assign && footprint && { footprint: footprint.id }),
    });
    if (!result) { return; }
    onChanged();
    onClose("Saved " + name + " in Components → " + result.name + ".");
  }

  return <Dialog title="PCB Component Wizard" className="pcb-component-wizard" showHelp={false}
    helpAvailable={false} busy={busy} error={error} submitDisabled={!ready} submitLabel="Save…"
    onSubmit={() => void run(save)} onCancel={() => onClose()}>
    <div className="pcw-grid">
      <label>Component name
        <input maxLength={128} value={name} onChange={event => { setName(event.target.value); setError(""); }} />
      </label>
      <div className="pcw-group">
        <label>Group
          <select value={destination} onChange={event => { setDestination(event.target.value); setError(""); }}>
            <option value="">New group</option>
            {groups.map(item => <option key={item.name}>{item.name}</option>)}
          </select>
        </label>
        {!existing && <label>New group name
          <input value={newGroup} maxLength={128} onChange={event => { setNewGroup(event.target.value); setError(""); }} />
        </label>}
      </div>
    </div>
    {nameError && <p role="alert">{nameError}</p>}
    <fieldset>
      <legend>Shape</legend>
      <div className="pcw-grid">
        <div>
          <div className="pcw-row">
            <select aria-label="DDB library" value={library?.name ?? ""} disabled={!library}
              onChange={event => { setSource(event.target.value); chooseShape(); }}>
              {!library && <option value="">{libraries ? "No DDB library" : "Loading…"}</option>}
              {ddb.map(item => <option key={item.name}>{item.name}</option>)}
            </select>
            <button type="button" disabled={!libraries} onClick={() => void run(importFile)}>Import DDB…</button>
          </div>
          {library ? <PartPicker key={library.revision} library={library.name} selection={shape} onChoose={chooseShape} />
            : libraries && <p>Import a .ddb file to choose a shape.</p>}
        </div>
        <div className="pcw-preview">
          {shapeError ? <p role="alert">{shapeError}</p> : symbol ? <>
            <SymbolPreview symbol={symbol} unit={1} style={1} />
            <div className="pcw-pins" role="list" aria-label="Contacts">
              {symbol.pins.map((pin,i) => <span role="listitem" key={i}><b>{pin.number}</b> {pin.name}</span>)}
            </div>
            {unsupported && <p role="alert">{unsupported}</p>}
          </> : <p>{shape ? "Loading shape…" : "Select a shape with ordinary, on-grid contacts and distinct ASCII pin names."}</p>}
        </div>
      </div>
      <p>Terminal numbers follow DDB drawing order. Verify physical pad numbering and orientation.</p>
    </fieldset>
    <fieldset>
      <legend><label><input type="checkbox" checked={assign}
        onChange={event => { setAssign(event.target.checked); chooseFootprint(); }} /> Assign a footprint in TIARA only</label></legend>
      {assign && <div className="pcw-grid">
        <PartPicker key={imports} selection={footprint} onChoose={chooseFootprint} />
        <div>
          <button type="button" onClick={() => void run(importFile)}>Import footprint…</button>
          {matchError ? <p role="alert">{matchError}</p> : match ? <Match result={match} />
            : <p>{!symbol || unsupported ? "Choose a supported shape first." : footprint ? "Checking pad numbers…" : "Select a session footprint to check its pad numbers."}</p>}
        </div>
      </div>}
      <p>The native .tsm keeps the original DDB shape. Only the local library copy stores the footprint link.</p>
    </fieldset>
    <label className="pcw-registry"><input type="checkbox" checked={appendRegistry}
      onChange={event => { setAppendRegistry(event.target.checked); setError(""); }} /> Add to existing registry</label>
    <p>{appendRegistry ? "After choosing a new .tsm file, select the .tcr registry to update."
      : "Save creates a new .tsm macro and a matching .tcr registry in the same folder."}</p>
  </Dialog>;
}
