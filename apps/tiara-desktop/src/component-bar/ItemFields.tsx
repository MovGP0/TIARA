import { Rsx } from "../instruments/Rsx";
import type { Component, Item, View } from "./types";
import { presentation } from "./RegistryTree";

export function fileMacro(): Component
{
  return { kind: "component", name: "Macro", code: 57, handler: "TMacroHandler",
    source: "$TINA\\MACROLIB\\Example.tsm", icon: 0, path: "" };
}

interface Props
{
  view: View;
  item: Item;
  readOnly: boolean;
  onChange: (item: Item) => void;
  onBrowse: () => void;
}

export function ItemFields({ view, item, readOnly, onChange, onBrowse }: Props)
{
  const preview = item.kind === "component" ? presentation(item) : {};
  function send(event: { type: "Browse" } | { type: "Change"; item: Item })
  {
    if (event.type === "Browse") { onBrowse(); return; }
    const next = event.item;
    if (next.kind === "component") {
      next.code ??= NaN;
      next.icon ??= NaN;
    }
    onChange(next);
  }
  return <Rsx view="ItemFields" send={send} snapshot={{
    item, readOnly, templates: view.templates, categories: view.categories, fileMacro: fileMacro(), ...preview,
  }} />;
}
