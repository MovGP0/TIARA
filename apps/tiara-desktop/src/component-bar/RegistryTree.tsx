import { Rsx } from "../instruments/Rsx";
import type { Component, Row } from "./types";

const icons = import.meta.glob("../../../../glyph/components/*.svg",
  { eager: true, query: "?url&no-inline", import: "default" }) as Record<string, string>;

export function presentation(item: Component)
{
  const stem = item.path.split("/").at(-1) || item.name.replace(/^id_component_/, "");
  const caption = stem.split("_").map(word => word.slice(0, 1).toUpperCase() + word.slice(1)).join(" ");
  return { caption, icon: icons[`../../../../glyph/components/${item.name}.svg`] };
}

interface Props
{
  rows: Row[];
  selected?: Row;
  disabled: boolean;
  onSelect: (id: number) => void;
  onDelete: () => void;
  showIcons: boolean;
}

export function RegistryTree({ rows, selected, disabled, onSelect, onDelete, showIcons }: Props)
{
  const entries = rows.map(row =>
  {
    if (row.kind !== "component") { return row; }
    const { caption, icon: glyph } = presentation(row);
    return { id: row.id, kind: row.kind, name: row.name, caption, glyph };
  });
  function send(event: { type: "Select"; id: number } | { type: "Delete" })
  {
    if (event.type === "Select") { onSelect(event.id); }
    else { onDelete(); }
  }
  return <Rsx view="RegistryTree" snapshot={{ rows: entries, selected: selected?.id, disabled, showIcons }} send={send} />;
}
