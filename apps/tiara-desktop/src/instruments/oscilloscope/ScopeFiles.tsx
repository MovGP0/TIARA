import type { FileCommand } from "../controls/file";
import { useState, type RefObject } from "react";
import { Rsx } from "../Rsx";
import type { ViewProps } from "./ScopeMath";
import { readReference, writeReference, referenceCsv, readSetup, writeSetup, snapshot, scopeCsv, type Reference } from "../scopeStorage";
import type { Scope, ScopeSettings } from "../scopeTypes";

export function download(name: string, type: string, data: string)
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
  const [setup, loaded] = useState<{ name: string; revision: number }>();
  const [error, fail] = useState("");
  const [busy, reading] = useState(false);
  const capture = scope?.capture;
  type FileAction =
    | { type: "LoadCommand"; reference: boolean; file: FileCommand; slot: number }
    | { type: "SaveSetupCommand" | "PlotCommand"; stem: string }
    | { type: "SaveRefCommand" | "CsvRefCommand"; stem: string; slot: number }
    | { type: "CsvCommand"; screen: boolean; stem: string }
    | { type: "StoreCommand"; slot: number; source: number; label: string }
    | { type: "ClearCommand"; slot: number }
    | { type: "EditCommand"; slot: number; patch: Partial<Reference> };
  async function dispatch(command: FileAction) {
    const slot = "slot" in command ? command.slot : -1;
    const current = view.references[slot];
    const store = (reference: Reference | null) =>
      edit({ references: view.references.map((r,i) => i === slot ? reference : r) });
    const stem = "stem" in command ? command.stem : "";
    try {
      switch (command.type) {
        case "LoadCommand": {
          const { file, reference } = command;
          if (file.type === "reading") { fail(""); return reading(true); }
          if (file.type === "failed") { return fail(file.value); }
          if (reference) { return store(readReference(file.value)); }
          const setup = readSetup(file.value);
          await load(setup.settings);
          edit(setup.view);
          return loaded(old => ({ name: setup.name, revision: (old?.revision ?? 0) + 1 }));
        }
        case "SaveSetupCommand": return download(stem + ".setup.json", "application/json", writeSetup(stem, settings, view));
        case "PlotCommand": fail(""); return download(stem + ".svg", "image/svg+xml", plotImage(panel.current));
        case "CsvCommand": fail(""); return capture && download(stem + (command.screen ? "-screen" : "-memory") + ".csv",
          "text/csv", scopeCsv(capture, settings, command.screen, zoom));
        case "StoreCommand": fail(""); return capture && store(snapshot(capture, settings, command.source, command.label));
        case "EditCommand": return current && store({ ...current, ...command.patch });
        case "ClearCommand": return store(null);
        case "SaveRefCommand": return current && download(stem + ".ref.json", "application/json", writeReference(current));
        case "CsvRefCommand": return current && download(stem + ".ref.csv", "text/csv", referenceCsv(current));
      }
    } catch (e) { fail(e instanceof Error ? e.message : String(e)); }
    finally { if (command.type === "LoadCommand" && command.file.type !== "reading") { reading(false); } }
  }
  return <Rsx view="ScopeFiles" snapshot={{
    disabled: busy || !scope, setup, error, capture: !!capture, main: view.screen.main,
    locked: !!scope?.frames?.recording || scope?.frames?.selected != null,
    references: view.references.map(r => r && { ...r, values: undefined }),
    available: capture?.channels.map(Boolean) ?? [], labels: settings.channels.map(c => c.label),
  }} send={dispatch} />;
}
