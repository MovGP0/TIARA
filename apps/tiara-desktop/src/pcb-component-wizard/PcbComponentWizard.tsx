import { useEffect, useRef, useState } from "react";
import { partsLibrary, savePcbComponent, type PcbComponentRequest } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { SymbolPreview } from "../parts/LibraryDrawing";
import type { FootprintComparison, Page, SavedLibrary, SymbolPart } from "../parts/types";
import { Dialog } from "../shared/Dialog";
import "./wizard.css";

type DialogEvent = {
  type: "DialogEvent";
  library: string | null;
  revision: number | null;
  request: PcbComponentRequest | null;
  compare: [number, number] | null;
};
type Picker = "shape" | "footprint";
type SearchQuery = { type: "SearchQuery"; picker: Picker; query: string; offset: number; reset: boolean };
type Command = DialogEvent | SearchQuery
  | { type: "ChooseEvent"; picker: Picker; id: number | null }
  | { type: "ImportedEvent"; resetShape: boolean; error: string }
  | { type: "ClearShapeEvent" | "ClearFootprintEvent" | "ClearErrorEvent" | "ImportCommand" };

function usePage(library?: string | null)
{
  const [request, setRequest] = useState<SearchQuery>();
  const [response, setResponse] = useState<{ page?: Page; error?: string }>({});
  useEffect(() =>
  {
    if (!request || (request.picker === "shape" && !library)) { return; }
    let current = true;
    const { query, offset } = request;
    const timer = window.setTimeout(() =>
    {
      const search = library ? partsLibrary.symbols(query, offset, library)
        : partsLibrary.search(query, offset, true);
      void search.then(page => { if (current) { setResponse({ page }); } })
        .catch(why => { if (current) { setResponse({ error: String(why) }); } });
    }, query ? 150 : 0);
    return () => { current = false; window.clearTimeout(timer); };
  }, [library, request]);

  return [response, (command: SearchQuery) => {
    setResponse({});
    setRequest(command);
  }] as const;
}

export function PcbComponentWizard({ onChanged, onClose }: {
  onChanged: () => void;
  onClose: (notice?: string) => void;
})
{
  const [dialog, setDialog] = useState<DialogEvent>();
  const [libraries, setLibraries] = useState<SavedLibrary[]>();
  const [imported, setImported] = useState<number>();
  const [refreshFailed, setRefreshFailed] = useState(false);
  const [imports, setImports] = useState(0);
  const [shapes, findShapes] = usePage(dialog?.library);
  const [footprints, findFootprints] = usePage();
  const [shape, setShape] = useState<number>();
  const [symbol, setSymbol] = useState<SymbolPart>();
  const [footprint, setFootprint] = useState<number>();
  const [comparison, setComparison] = useState<FootprintComparison>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [shapeError, setShapeError] = useState("");
  const [matchError, setMatchError] = useState("");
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

  function chooseFootprint(id?: number)
  {
    setDialog(previous => previous && { ...previous, request: null, compare: null });
    setFootprint(id);
    setComparison(undefined);
    setMatchError("");
    setError("");
  }
  function chooseShape(id?: number)
  {
    setShape(id);
    setSymbol(undefined);
    setShapeError("");
    chooseFootprint();
  }
  useEffect(() =>
  {
    if (shape === undefined) { return; }
    let current = true;
    void partsLibrary.detail(shape).then(({asset}) =>
    {
      if (!current) { return; }
      if (asset.kind !== "symbol") { throw new Error("Choose an imported DDB symbol."); }
      setSymbol(asset.data);
    }).catch(why => { if (current) { setShapeError(String(why)); } });
    return () => { current = false; };
  }, [shape]);

  const [symbolId, footprintId] = dialog?.compare ?? [];
  useEffect(() =>
  {
    if (symbolId === undefined || footprintId === undefined ||
        shape !== symbolId || footprint !== footprintId) { return; }
    let current = true;
    void partsLibrary.compare(symbolId, footprintId).then(result => { if (current) { setComparison(result); } })
      .catch(why => { if (current) { setMatchError(String(why)); } });
    return () => { current = false; };
  }, [shape, footprint, symbolId, footprintId]);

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
    try { setLibraries(await partsLibrary.libraries()); }
    catch (why)
    {
      chooseShape();
      setRefreshFailed(true);
      setLibraries([]);
      throw why;
    }
    setRefreshFailed(false);
    setImported(id);
  }

  function send(command: Command)
  {
    switch (command.type)
    {
      case "SearchQuery":
        if (command.picker === "shape") {
          if (command.reset) { chooseShape(); }
          findShapes(command);
        } else {
          if (command.reset) { chooseFootprint(); }
          findFootprints(command);
        }
        break;
      case "ChooseEvent":
        if (command.picker === "shape") { chooseShape(command.id ?? undefined); }
        else { chooseFootprint(command.id ?? undefined); }
        break;
      case "DialogEvent": setDialog(command); break;
      case "ClearErrorEvent": setError(""); break;
      case "ClearShapeEvent": chooseShape(); break;
      case "ClearFootprintEvent": chooseFootprint(); break;
      case "ImportCommand": void run(importFile); break;
      case "ImportedEvent":
        if (command.resetShape) { chooseShape(); } else { chooseFootprint(); }
        setImports(count => count + 1);
        setError(command.error);
        setImported(undefined);
        break;
    }
  }

  const request = dialog?.request;
  async function save()
  {
    if (!request) { return; }
    const result = await savePcbComponent(request);
    if (!result) { return; }
    onChanged();
    onClose("Saved " + request.name + " in Components → " + result.name + ".");
  }

  return <Dialog title="PCB Component Wizard" className="pcb-component-wizard" showHelp={false}
    helpAvailable={false} busy={busy || imported !== undefined} error={error} submitDisabled={!request}
    submitLabel="Save…" onSubmit={() => void run(save)} onCancel={() => onClose()}>
    <Rsx view="PcbComponentWizard" send={send}
      snapshot={{ libraries, imported, refreshFailed, previousRevision: dialog?.revision, shapes, footprints, imports, shape, symbol,
        shapeError, footprint, comparison, matchError }}
      slots={{
        preview: symbol && <SymbolPreview symbol={symbol} unit={1} style={1} />,
      }} />
  </Dialog>;
}
