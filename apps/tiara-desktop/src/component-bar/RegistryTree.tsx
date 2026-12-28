import { useLayoutEffect, useRef, useState } from "react";
import { Icon } from "../Icon";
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
  const [collapsed, setCollapsed] = useState(new Set<number>());
  const tree = useRef<HTMLDivElement>(null);
  const focus = useRef(false);
  function expand(id: number, open: boolean)
  {
    setCollapsed(previous =>
    {
      const next = new Set(previous);
      if (open) { next.delete(id); } else { next.add(id); }
      return next;
    });
  }
  let group: number | undefined;
  const nodes = rows.map(row =>
  {
    if (row.kind === "group") { group = row.id; }
    if (row.kind === "include") { group = undefined; }
    return { row, parent: row.kind === "component" ? group : undefined };
  });
  const owner = nodes.find(node => node.row.id === selected?.id)?.parent;
  const visible = nodes.filter(({ parent }) => parent === undefined || parent === owner || !collapsed.has(parent));
  useLayoutEffect(() =>
  {
    if (owner !== undefined && collapsed.has(owner)) { expand(owner, true); }
    const current = tree.current?.querySelector<HTMLElement>('[aria-selected="true"]');
    current?.scrollIntoView({ block: "nearest" });
    if (focus.current) { current?.focus(); focus.current = false; }
  }, [selected?.id, owner]);
  return <div ref={tree} className="bar-tree" role="tree" aria-label="Groups and components">
    {visible.map(({ row, parent }, index) =>
    {
      const { icon, caption } = row.kind === "component" ? presentation(row) : { icon: undefined, caption: row.name };
      const isGroup = row.kind === "group";
      const expanded = isGroup ? !collapsed.has(row.id) : undefined;
      const chosen = selected?.id === row.id;
      return <button key={row.id} type="button" role="treeitem" aria-level={parent === undefined ? 1 : 2}
        title={row.name} aria-expanded={expanded} aria-selected={chosen} tabIndex={chosen ? 0 : -1}
        disabled={disabled} onClick={() => onSelect(row.id)} onDoubleClick={() => { if (isGroup) { expand(row.id, !expanded); } }}
        onKeyDown={event =>
        {
          let target: number | undefined;
          switch (event.key)
          {
            case "ArrowUp": target = visible[index - 1]?.row.id; break;
            case "ArrowDown": target = visible[index + 1]?.row.id; break;
            case "Home": target = visible[0].row.id; break;
            case "End": target = visible.at(-1)?.row.id; break;
            case "ArrowLeft":
              if (expanded) { expand(row.id, false); } else { target = parent; }
              break;
            case "ArrowRight":
              if (isGroup && !expanded) { expand(row.id, true); }
              else if (isGroup && visible[index + 1]?.parent === row.id) { target = visible[index + 1].row.id; }
              break;
            case "Delete": onDelete(); break;
            default: return;
          }
          event.preventDefault();
          if (target !== undefined && target !== selected?.id) { focus.current = true; onSelect(target); }
        }}>
        {isGroup && <span className="bar-disclosure" aria-hidden="true"
          onClick={() => expand(row.id, !expanded)} onDoubleClick={event => event.stopPropagation()}><Icon name="chevron" /></span>}
        {showIcons && (icon ? <img alt="" src={icon} /> : <Icon name={isGroup ? "open" : row.kind === "include" ? "library" : "circuit"} />)}
        <span className="bar-row-name">{caption}
          {row.kind === "component" && !icon && row.name !== caption && <small>{row.name}</small>}
        </span>
        {row.kind === "group" && !row.visible && <small>Hidden</small>}
        {row.kind === "include" && <small>Include</small>}
      </button>;
    })}
  </div>;
}
