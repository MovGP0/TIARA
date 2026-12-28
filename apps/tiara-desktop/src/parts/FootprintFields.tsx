import { useState } from "react";
import { ModelUnits, type ModelControls } from "./ModelUnits";
import { drawing, primitive, titles } from "./footprintItems";
import { append, find, parse, put, quote, splice, words, type Node, type Path } from "./footprintRecord";
import type { FootprintRecord } from "./types";

type Props = { item: FootprintRecord; change: (text: string) => void; board: boolean; model?: ModelControls };
const zoneChoices = { "-1": "Inherit", "0": "None", "1": "Thermal relief", "2": "Solid", "3": "Thermal on through-hole" };

function choice(label: string, value: string, options: string[] | Record<string, string>, set: (value: string) => void)
{
  const entries = Array.isArray(options) ? options.map(key => [key, key]) : Object.entries(options);
  return <label>{label}<select aria-label={label} value={value} onChange={event => set(event.target.value)}>
    {!entries.some(([key]) => key === value) && <option>{value}</option>}
    {entries.map(([key, name]) => <option key={key} value={key}>{name}</option>)}
  </select></label>;
}

function controls(source: string, root: Node, change: (text: string) => void)
{
  const node = (...path: Path) => find(root, path);
  const read = (...path: Path) => node(...path)?.value ?? "";
  const set = (path: Path, text: string) => change(put(source, path, text));
  const select = (name: string, path: Path, options: string[] | Record<string, string>, fallback = "") =>
    choice(name, read(...path) || fallback, options, value => set(path, value));
  function number(name: string, path: Path, optional = false)
  {
    const token = node(...path);
    const insert = token?.items || token?.value === "unlocked";
    return <label>{name}<input inputMode="decimal" value={insert ? "" : read(...path)}
      placeholder={optional ? "Inherit" : path.includes("scale") || path.includes("opacity") ? "1" : "0"}
      onChange={event => {
        const value = event.target.value.trim();
        const raw = /^[-+.\deE]+$/.test(value) ? value : quote(value);
        if (!value && optional) { set(path.slice(0, -1), ""); }
        else if (insert && token) { change(splice(source, token.start, token.start, raw + " ")); }
        else { set(path, raw); }
      }} /></label>;
  }
  const text = (name: string, path: Path) => <label className="fe-wide">{name}
    <input value={read(...path)} onChange={event => set(path, quote(event.target.value))} /></label>;
  function list(name: string, path: Path, quoted: boolean)
  {
    const values = node(...path)?.items?.slice(1) ?? [];
    if (values.some(n => n.items || /\s/.test(n.value))) { return <p>Use KiCad source to edit {name.toLowerCase()}.</p>; }
    return <label className="fe-wide">{name}
      <input value={values.map(n => n.value).join(" ")}
        onChange={event => {
          const names = words(event.target.value);
          const tokens = names.map(s => quoted || !/^[a-zA-Z0-9_-]+$/.test(s) ? quote(s) : s);
          if (/\s$/.test(event.target.value)) { tokens.push('""'); }
          set(path, "(" + read(...path, 0) + " " + tokens.join(" ") + ")");
        }} /></label>;
  }
  function flag(name: string, path: Path)
  {
    const key = String(path.at(-1));
    const bare = node(...path.slice(0, -1))?.items?.find(n => !n.items && source.slice(n.start, n.end) === key);
    const enabled = bare || (node(...path) && read(...path, 1) !== "no");
    return <label className="fe-check"><input type="checkbox" checked={!!enabled} onChange={event =>
      bare ? change(splice(source, bare.start, bare.end, "")) : set(path, "(" + key + (event.target.checked ? " yes)" : " no)"))} />{name}</label>;
  }
  const pair = (label: string, path: Path) => <>{number(label + " X", [...path, 1])}{number(label + " Y", [...path, 2])}</>;
  return { source, root, change, node, read, set, number, text, list, select, flag, pair };
}

type Fields = ReturnType<typeof controls>;

function Points({ fields: f, path, fixed }: { fields: Fields; path: Path; fixed: boolean })
{
  const points = f.node(...path)?.items ?? [];
  return <>
    {points.map((point, index) => point.items?.[0]?.value === "xy" && <div key={index} className="fe-row fe-wide">
      {f.pair("Point " + index, [...path, index])}
      {!fixed && <button type="button" aria-label={"Remove point " + index} disabled={points.length <= 4}
        onClick={() => f.set([...path, index], "")}>×</button>}
    </div>)}
    {!fixed && <button type="button" onClick={() => f.change(append(f.source, path, "(xy 0 0)"))}>Add point</button>}
  </>;
}

function Drawing({ fields: f, tag }: { fields: Fields; tag: string })
{
  const kind = tag.slice(3);
  const pad = tag.startsWith("gr_");
  return <>
    {kind === "poly" || kind === "curve" ? <Points fields={f} path={["pts"]} fixed={kind === "curve"} /> : <>
      {kind === "circle" ? f.pair("Center", ["center"]) : f.pair("Start", ["start"])}
      {kind === "arc" && f.pair("Midpoint", ["mid"])}
      {f.pair("End", ["end"])}
    </>}
    {f.number("Stroke width", f.node("stroke") ? ["stroke", "width", 1] : ["width", 1])}
    {f.node("stroke") && f.select("Stroke type", ["stroke", "type", 1], ["default", "solid", "dash", "dot", "dash_dot", "dash_dot_dot"])}
    {["rect", "circle", "poly"].includes(kind) && f.select("Fill", ["fill", 1], pad ? ["no", "yes"] : ["none", "solid"], pad ? "no" : "none")}
    {!pad && f.text("Layer", ["layer", 1])}
  </>;
}

function Primitives({ fields: f }: { fields: Fields })
{
  const [kind, setKind] = useState("poly");
  return <>
    <h4>Custom shape</h4>
    {f.select("Anchor", ["options", "anchor", 1], ["rect", "circle"])}
    {f.select("Clearance outline", ["options", "clearance", 1], ["outline", "convexhull"])}
    {f.node("primitives")?.items?.map((node, i) => {
      const tag = node.items?.[0]?.value;
      if (!tag) { return null; }
      const source = f.source.slice(node.start, node.end);
      const fields = controls(source, parse(source)!, value => f.set(["primitives", i], value));
      return <details className="fe-wide" key={i}>
        <summary>{i} · {titles["fp_" + tag.slice(3)] ?? tag}</summary>
        <div className="fe-fields">{drawing[tag.slice(3)] ? <Drawing fields={fields} tag={tag} /> : <p>Edit this primitive in KiCad source.</p>}
          <button type="button" className="fe-wide" onClick={() => f.set(["primitives", i], "")}>Remove primitive</button>
        </div>
      </details>;
    })}
    {choice("Primitive", kind, Object.fromEntries(Object.keys(drawing).map(s => [s, titles["fp_" + s]])), setKind)}
    <button type="button" onClick={() => f.change(append(f.source, ["primitives"], primitive(kind)))}>Add primitive</button>
  </>;
}

function Drill({ fields: f }: { fields: Fields })
{
  const oval = f.read("drill", 1) === "oval";
  const diameter = f.node("drill", oval ? 2 : 1);
  const height = f.node("drill", 3);
  return <>
    <h4>Drill</h4>
    {choice("Hole shape", oval ? "Slot" : "Round", ["Round", "Slot"], () => {
      if (!diameter) { return; }
      const value = diameter.value;
      f.change(splice(f.source, f.node("drill", 1)!.start, oval && height && !height.items ? height.end : diameter.end,
        oval ? value : "oval " + value + " " + value));
    })}
    {f.number(oval ? "Slot width" : "Diameter", ["drill", oval ? 2 : 1])}
    {oval && f.number("Slot height", ["drill", 3])}
    {f.pair("Drill offset", ["drill", "offset"])}
  </>;
}

function Pad({ fields: f }: { fields: Fields })
{
  const shape = f.read(3);
  function setShape(value: string)
  {
    let source = put(f.source, [3], value);
    const extras: Record<string, string[]> = { roundrect: ["roundrect_rratio", "chamfer_ratio", "chamfer"], trapezoid: ["rect_delta"], custom: ["options", "primitives"] };
    for (const key of extras[shape] ?? []) { if (f.node(key)) { source = put(source, [key], ""); } }
    if (value === "roundrect" && !f.node("roundrect_rratio")) { source = put(source, ["roundrect_rratio"], "(roundrect_rratio 0.25)"); }
    if (value === "trapezoid" && !f.node("rect_delta")) { source = put(source, ["rect_delta"], "(rect_delta 0 0)"); }
    if (value === "custom")
    {
      if (!f.node("options")) { source = put(source, ["options"], "(options (clearance outline) (anchor rect))"); }
      if (!f.node("primitives")) { source = append(source, ["primitives"], primitive("poly")); }
    }
    f.change(source);
  }
  return <>
    <p>{f.read(2).replaceAll("_", " ")}{f.node("net") && " · Net " + (f.read("net", 2) || f.read("net", 1))}</p>
    {f.pair("Position", ["at"])}
    {f.number("Rotation (°)", ["at", 3])}
    {choice("Shape", shape, ["circle", "rect", "oval", "trapezoid", "roundrect", "custom"], setShape)}
    {f.number("Width", ["size", 1])}{f.number("Height", ["size", 2])}
    {shape === "roundrect" && <>{f.number("Corner radius ratio", ["roundrect_rratio", 1])}
      {f.number("Chamfer ratio", ["chamfer_ratio", 1], true)}
      {f.node("chamfer") && f.list("Chamfer corners", ["chamfer"], false)}</>}
    {shape === "trapezoid" && f.pair("Taper", ["rect_delta"])}
    {f.list("Layers", ["layers"], true)}
    {shape === "custom" && <Primitives fields={f} />}
    {f.node("drill") && <Drill fields={f} />}
    <h4>Mask and paste</h4>
    {f.number("Mask expansion", ["solder_mask_margin", 1], true)}
    {f.number("Paste margin", ["solder_paste_margin", 1], true)}
    {f.number("Paste ratio", [f.node("solder_paste_ratio") ? "solder_paste_ratio" : "solder_paste_margin_ratio", 1], true)}
    <h4>Copper and zones</h4>
    {f.number("Clearance", ["clearance", 1], true)}
    {f.select("Zone connection", ["zone_connect", 1], zoneChoices, "-1")}
    {f.number("Thermal gap", ["thermal_gap", 1], true)}
    {f.number("Thermal bridge width", [f.node("thermal_width") ? "thermal_width" : "thermal_bridge_width", 1], true)}
    {f.number("Bridge angle (°)", ["thermal_bridge_angle", 1], true)}
  </>;
}

function Content({ fields: f, item, board, model }: Props & { fields: Fields })
{
  const tag = item.tag;
  if (tag === "pad") { return <Pad fields={f} />; }
  if (tag === "locked" || tag === "placed")
  {
    return <label className="fe-check"><input type="checkbox" checked={f.read(1) !== "no"}
      onChange={e => f.change("(" + tag + (e.target.checked ? " yes)" : " no)"))} />{tag === "placed" ? "Placed" : "Locked"}</label>;
  }
  if (tag === "at") { return <>{f.pair("Board", [])}{f.number("Rotation (°)", [3])}
    <p>TIARA adds the rotation change to the stored angles of existing pads and text.</p></>; }
  if (tag === "layer") { return board ? <p>{f.read(1)} · Fixed on board</p> :
    choice("Copper side", f.read(1), ["F.Cu", "B.Cu"], value => f.set([1], quote(value))); }
  if (tag === "tags" || tag === "descr") { return f.text(titles[tag], [1]); }
  if (tag === "attr" || tag === "private_layers") { return f.list(titles[tag], [], tag === "private_layers"); }
  if (tag === "zone_connect") { return f.select("Zone connection", [1], zoneChoices); }
  if (tag === "property" || tag === "fp_text" || tag === "fp_text_box")
  {
    return <>
      {tag === "property" && !/^(reference|value)$/i.test(f.read(1)) && f.text("Property name", [1])}
      {board && tag !== "fp_text_box" && /^reference$/i.test(f.read(1)) ? <p>Board reference · {f.read(2)}</p>
        : f.text(tag === "property" ? "Value" : "Text", [tag === "fp_text_box" ? 1 : 2])}
      {tag === "fp_text_box" ? f.node("pts") ? <Points fields={f} path={["pts"]} fixed /> :
        <>{f.pair("Start", ["start"])}{f.pair("End", ["end"])}</> : f.pair("Position", ["at"])}
      {f.number("Rotation (°)", tag === "fp_text_box" ? ["angle", 1] : ["at", 3])}
      {tag !== "fp_text_box" && f.flag("Hidden", ["hide"])}
      {f.text("Layer", ["layer", 1])}
      <h4>Font</h4>
      {f.pair("Size", ["effects", "font", "size"])}
      {f.number("Thickness", ["effects", "font", "thickness", 1])}
      {f.flag("Bold", ["effects", "font", "bold"])}
      {f.flag("Italic", ["effects", "font", "italic"])}
    </>;
  }
  if (tag.startsWith("fp_") && drawing[tag.slice(3)]) { return <Drawing fields={f} tag={tag} />; }
  if (tag === "model")
  {
    return <>
      {f.text("Model file", [1])}
      {model && <ModelUnits controls={model} text={item.text} change={f.change} />}
      {(model ? ["scale","rotate"] : ["offset","scale","rotate"]).map(name => <div className="fe-wide" key={name}><h4>{name === "rotate" ? "Rotation (°)" : name === "offset" ? "Offset" : "Scale"}</h4>
        <div className="fe-row">{["X", "Y", "Z"].map((axis, i) =>
          <div key={i}>{f.number(name + " " + axis, [name === "offset" && f.node("at") ? "at" : name, "xyz", i+1])}</div>)}</div></div>)}
      {f.number("Opacity", ["opacity", 1])}{f.flag("Hidden", ["hide"])}
    </>;
  }
  if (tag === "zone")
  {
    return <>
      {f.node("layers") ? f.list("Layers", ["layers"], true) : f.text("Layer", ["layer", 1])}
      {f.number("Priority", ["priority", 1])}{f.number("Minimum thickness", ["min_thickness", 1])}
      {f.number("Clearance", ["connect_pads", "clearance", 1])}
      {f.node("keepout") && <><h4>Keepout</h4>{["tracks", "vias", "pads", "copperpour", "footprints"].map(key =>
        <div key={key}>{f.select(key, ["keepout", key, 1], { allowed: "Allowed", not_allowed: "Keep out" })}</div>)}</>}
      {f.root.items?.map((node, i) => node.items?.[0]?.value === "polygon" && <div className="fe-wide fe-fields" key={i}>
        <h4>Boundary</h4><Points fields={f} path={[i, "pts"]} fixed={false} /></div>)}
    </>;
  }
  if (tag === "group") { return <>{f.text("Group name", [1])}{f.list("Member IDs", ["members"], true)}<p>Separate existing item IDs with spaces.</p></>; }
  return titles[tag] ? f.number(titles[tag], [1]) : <p>Use KiCad source to edit this item.</p>;
}

export function FootprintFields(props: Props)
{
  const { text, tag } = props.item;
  const root = parse(text);
  if (!root || (root.items?.[0]?.value ?? root.value) !== tag) { return <p>Finish this record in KiCad source.</p>; }
  return <div className="fe-fields"><Content {...props} fields={controls(text, root, props.change)} /></div>;
}
