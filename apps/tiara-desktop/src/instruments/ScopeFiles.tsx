import { useState, type RefObject } from "react";
import { PanelKey } from "./controls/PanelControls";
import { Numeric, type ViewProps } from "./ScopeMath";
import { readReference, writeReference, referenceCsv, readSetup, writeSetup, snapshot, scopeCsv, type Reference } from "./scopeStorage";
import type { Scope, ScopeSettings } from "./scopeTypes";

function download(name: string, type: string, data: string)
{
  const link = document.createElement("a");
  link.download = name.replace(/[^\w.-]+/g, "_");
  link.href = URL.createObjectURL(new Blob([data], { type }));
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

function plotImage(panel: HTMLElement | null)
{
  const svg = panel?.querySelector(".scope-display svg");
  if (!svg) { throw Error("Restore the main view first"); }
  // Serialize geometry and resolved colors only. Do not copy application CSS,
  // external resources, scripts or other windows into the exported SVG.
  const copy = svg.cloneNode(true) as SVGSVGElement;
  copy.setAttribute("width", "1000");
  copy.setAttribute("height", "800");
  const elements = copy.querySelectorAll("*");
  svg.querySelectorAll("*").forEach((original,i) => {
    const style = getComputedStyle(original);
    for (const prop of ["stroke","stroke-width","stroke-linecap","stroke-dasharray","fill","fill-opacity","opacity","font-size"])
    {
      elements[i].setAttribute(prop, style.getPropertyValue(prop));
    }
  });
  const background = document.createElementNS("http://www.w3.org/2000/svg","rect");
  background.setAttribute("width","100%");
  background.setAttribute("height","100%");
  background.setAttribute("fill","#071016");
  copy.prepend(background);
  return new XMLSerializer().serializeToString(copy);
}

export function ScopeFiles({ scope, settings, view, edit, panel, zoom, load }: ViewProps & {
  scope?: Scope; settings: ScopeSettings; panel: RefObject<HTMLDivElement | null>;
  zoom?: [number, number]; load: (settings: ScopeSettings) => Promise<void>;
})
{
  const [slot, choose] = useState(0);
  const [source, select] = useState(0);
  const [title, name] = useState("Scope");
  const [error, fail] = useState("");
  const [busy, reading] = useState(false);
  const stem = title.trim() || "Scope";
  const current = view.references[slot];
  const capture = scope?.capture;
  const store = (reference: Reference | null) =>
    edit({ references: view.references.map((r,i) => i === slot ? reference : r) });
  const change = (patch: Partial<Reference>) => { if (current) { store({ ...current, ...patch }); } };
  const exec = async (action: () => void | Promise<void>) => {
    fail("");
    try { await action(); }
    catch (e) { fail(e instanceof Error ? e.message : String(e)); }
  };
  const input = (reference: boolean) => <label>Load {reference ? "reference" : "setup"}
    <input type="file" accept=".json" onChange={event => {
      const file = event.target.files?.[0];
      event.target.value = "";
      if (!file) { return; }
      void exec(async () => {
        if (file.size > 4 * 1024 * 1024) { throw Error("Maximum file size is 4 MiB"); }
        reading(true);
        try
        {
          const text = await file.text();
          if (reference) { store(readReference(text)); }
          else
          {
            const setup = readSetup(text);
            await load(setup.settings);
            edit(setup.view);
            name(setup.name);
          }
        }
        finally { reading(false); }
      });
    }} />
  </label>;

  return <fieldset disabled={busy || !scope}>
    <label>File name<input value={title} type="text" maxLength={48} onChange={e => name(e.target.value)} /></label>
    {error && <span role="alert">{error}</span>}
    <div className="scope-pair">
      <PanelKey onPress={() => download(stem + ".setup.json", "application/json", writeSetup(stem, settings, view))}>Save setup</PanelKey>
      <PanelKey disabled={!capture || !view.screen.main}
        onPress={() => exec(() => download(stem + ".svg", "image/svg+xml", plotImage(panel.current)))}>Plot SVG</PanelKey>
      {[true,false].map(screen => <PanelKey key={String(screen)} disabled={!capture}
        onPress={() => exec(() => download(stem + (screen ? "-screen" : "-memory") + ".csv", "text/csv",
          scopeCsv(capture!, settings, screen, zoom)))}>{screen ? "Screen CSV" : "Memory CSV"}</PanelKey>)}
    </div>
    <small>Screen exports the visible time interval or zoom selection. Memory includes all captured samples.</small>
    <fieldset disabled={scope?.frames?.recording || scope?.frames?.selected != null}>{input(false)}</fieldset>
    <small>TIARA setup files contain controls and display settings. Wiring, logs and references stay with this scope.</small>
    <div className="scope-pair">
      <label>Reference slot<select value={slot} onChange={e => choose(Number(e.target.value))}>
        {view.references.map((r,i) => <option key={i} value={i}>Ref{i+1}{r ? " · " + r.label : ""}</option>)}
      </select></label>
      <label>Save from<select value={source} onChange={e => select(Number(e.target.value))}>
        {settings.channels.map((_,i) => <option key={i} value={i}>CH{i+1}</option>)}
      </select></label>
    </div>
    <PanelKey disabled={!capture?.channels[source]} onPress={() =>
      exec(() => store(snapshot(capture!, settings, source, settings.channels[source].label || "CH" + (source + 1))))}>
      {current ? "Replace" : "Store"} Ref{slot+1}
    </PanelKey>
    {current && <>
      <label>Reference label<input value={current.label} type="text" maxLength={48} onChange={e => change({ label:e.target.value })} /></label>
      <div className="scope-pair" key={slot}>
        <Numeric label={"Ref " + current.unit + "/div"} min={Number.MIN_VALUE} value={current.scale} change={scale => change({scale})} />
        <Numeric label="Ref offset" value={current.offset} change={offset => change({offset})} />
        <Numeric label="Ref shift (s)" value={current.shift} change={shift => change({shift})} />
        <PanelKey pressed={current.enabled} onPress={() => change({ enabled: !current.enabled })}>Show ref</PanelKey>
        <PanelKey onPress={() => download(stem + ".ref.json","application/json",writeReference(current))}>Save ref</PanelKey>
        <PanelKey onPress={() => download(stem + ".ref.csv","text/csv",referenceCsv(current))}>Ref CSV</PanelKey>
      </div>
      <PanelKey onPress={() => store(null)}>Clear Ref{slot+1}</PanelKey>
    </>}
    {input(true)}
  </fieldset>;
}
