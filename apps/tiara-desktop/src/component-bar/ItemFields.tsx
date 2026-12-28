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
  if (item.kind === "include")
  {
    return <><h3>Included file</h3><p>{item.name}</p><p className="bar-note">Includes are protected. Select a group to add components.</p></>;
  }
  if (item.kind === "group")
  {
    return <fieldset disabled={readOnly} className="bar-fields">
      <label>Group name<input value={item.name} onChange={event => onChange({ ...item, name: event.target.value })} /></label>
      <label>Group icon<input value={item.icon} onChange={event => onChange({ ...item, icon: event.target.value })} /></label>
      <label className="dialog-check"><input type="checkbox" checked={item.visible}
        onChange={event => onChange({ ...item, visible: event.target.checked })} />Visible on component bar</label>
    </fieldset>;
  }
  const macro = item.handler === "TMacroHandler";
  const { caption, icon } = presentation(item);
  function useTemplate(key: string)
  {
    if (key === "macro") { onChange(fileMacro()); }
    else if (key.startsWith("category:"))
    {
      const category = view.categories[Number(key.slice(9))].replace(/^\[|\]$/g, "");
      onChange({ kind: "component", name: category, code: -1100, handler: "TSpiceMacroCompHandler",
        source: `[${category}]`, icon: 0, path: "" });
    }
    else if (key) { onChange(view.templates[Number(key)].item); }
  }
  return <fieldset disabled={readOnly} className="bar-fields">
    <div className="bar-preview" aria-label="Component caption preview">
      {icon && <img alt="" src={icon} />}<strong>{caption || "Untitled"}</strong>
    </div>
    {!readOnly && <label>Template<select value="" onChange={event => useTemplate(event.target.value)}>
      <option value="" disabled>Choose a template…</option>
      <option value="macro">File macro</option>
      {!!view.templates.length && <optgroup label="Components">{view.templates.map((template, index) =>
        <option key={index} value={index}>{template.label}</option>)}</optgroup>}
      {!!view.categories.length && <optgroup label="Model categories">{view.categories.map((category, index) =>
        <option key={index} value={`category:${index}`}>{category}</option>)}</optgroup>}
    </select></label>}
    <label>Component ID<input value={item.name} onChange={event => onChange({ ...item, name: event.target.value })} /></label>
    {!readOnly && item.name.startsWith("id_component_") &&
      <p className="bar-note">Changing a stock ID can disable automatic placement.</p>}
    <div className="bar-source">
      <label>{macro ? "Macro file" : "Source"}<input value={item.source} onChange={event => onChange({ ...item, source: event.target.value })} /></label>
      {!readOnly && <button type="button" onClick={onBrowse} title="Select a macro from the installed MACROLIB folder">Browse macro…</button>}
    </div>
    <div className="bar-field-pair">
      <label>Handler<input value={item.handler} onChange={event => onChange({ ...item, handler: event.target.value })} /></label>
      <label>Code<input type="number" step={1} value={Number.isFinite(item.code) ? item.code : ""}
        onChange={event => onChange({ ...item, code: event.target.valueAsNumber })} /></label>
    </div>
    <div className="bar-field-pair">
      <label>Icon path<input value={item.path} onChange={event => onChange({ ...item, path: event.target.value })} /></label>
      <label>Icon index<input type="number" min={0} step={1} value={Number.isFinite(item.icon) ? item.icon : ""}
        onChange={event => onChange({ ...item, icon: event.target.valueAsNumber })} /></label>
    </div>
    <p className="bar-note">The last part of the icon path supplies the caption. Leave it empty to use the component ID.</p>
  </fieldset>;
}
