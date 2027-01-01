import type { FileCommand } from "../controls/file";
import { useState, type RefObject } from "react";
import { Rsx } from "../Rsx";
import type { ViewProps } from "./ScopeMath";
import { readReference, writeReference, referenceCsv, readSetup, writeSetup, snapshot, scopeCsv, type Reference } from "../scopeStorage";
import type { Scope, ScopeSettings } from "../scopeTypes";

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
  type Command =
    | { type: "LoadCommand"; reference: boolean; file: FileCommand }
    | { type: "NameCommand"; title: string }
    | { type: "SaveSetupCommand" | "PlotCommand" | "StoreCommand" | "ClearCommand" | "SaveRefCommand" | "CsvRefCommand" }
    | { type: "CsvCommand"; screen: boolean }
    | { type: "SlotCommand" | "SourceCommand"; index: number }
    | { type: "EditCommand"; patch: Partial<Reference> };
  return <Rsx view="ScopeFiles" snapshot={{
    disabled: busy || !scope, title, error, capture: !!capture, main: view.screen.main,
    locked: !!scope?.frames?.recording || scope?.frames?.selected != null,
    source, slot, references: view.references.map(r => r?.label), available: !!capture?.channels[source],
    current: current && { ...current, values: undefined },
  }} send={(command: Command) => {
    switch (command.type) {
      case "LoadCommand": {
        const { file, reference } = command;
        if (file.type === "reading") { fail(""); return reading(true); }
        if (file.type === "failed") { reading(false); return fail(file.value); }
        return exec(async () => {
          if (reference) { store(readReference(file.value)); return; }
          const setup = readSetup(file.value);
          await load(setup.settings);
          edit(setup.view);
          name(setup.name);
        }).finally(() => reading(false));
      }
      case "NameCommand": return name(command.title);
      case "SaveSetupCommand": return download(stem + ".setup.json", "application/json", writeSetup(stem, settings, view));
      case "PlotCommand": return exec(() => download(stem + ".svg", "image/svg+xml", plotImage(panel.current)));
      case "CsvCommand": return capture && exec(() => download(stem + (command.screen ? "-screen" : "-memory") + ".csv",
        "text/csv", scopeCsv(capture, settings, command.screen, zoom)));
      case "SlotCommand": return choose(command.index);
      case "SourceCommand": return select(command.index);
      case "StoreCommand": return capture && exec(() =>
        store(snapshot(capture, settings, source, settings.channels[source].label || "CH" + (source + 1))));
      case "EditCommand": return change(command.patch);
      case "ClearCommand": return store(null);
      case "SaveRefCommand": return current && download(stem + ".ref.json", "application/json", writeReference(current));
      case "CsvRefCommand": return current && download(stem + ".ref.csv", "text/csv", referenceCsv(current));
    }
  }} />;
}
