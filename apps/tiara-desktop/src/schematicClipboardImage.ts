import { svgClipboardImage, svgNamespace } from "./svgClipboard";

const objectIds = ["part", "wire", "shape", "note", "picture", "title-block", "net-label"].map((kind) => `data-${kind}-id`);
const decorations = ".part-hit, .wire-hit, [data-annotation-hit]:not(text), .selection-box, .selection-rectangle, [data-optimization-target], [data-control-object]";

/** Capture drawing objects in sheet order and measure them in world coordinates. */
export async function schematicClipboardImage(source: SVGSVGElement, ids: number[], wholeSheet = false): Promise<Uint8Array>
{
  const world = source.querySelector('[data-testid="world"]');
  if (!world || source.dataset.dragging === "true")
  {
    throw new Error("Finish the schematic gesture before copying its image.");
  }
  const copy = source.cloneNode(false) as SVGSVGElement;
  const drawing = document.createElementNS(svgNamespace, "g");
  const selected = new Set(ids.map(String));
  const found = new Set<string>();
  // Dioxus SVG layers mount in a transparent group at the same world transform.
  const objects = [...world.children].flatMap(element => element.matches("g.rsx-root") ? [...element.children] : [element]);
  for (const element of objects)
  {
    const id = objectIds.map((name) => element.getAttribute(name)).find((value) => value !== null);
    const labelFor = element.getAttribute("data-wire-label-for") ?? element.getAttribute("data-virtual-label-for") ?? element.getAttribute("data-label-owner");
    const sheetDetail = wholeSheet && element.matches(".wire-junction, .net-name");
    if (!sheetDetail && (!id || !selected.has(id)) && (!labelFor || !selected.has(labelFor))) { continue; }
    if (id && selected.has(id)) { found.add(id); }
    const titleError = element.getAttribute("data-title-block-error");
    if (titleError) { throw new Error(titleError); }
    if (element.hasAttribute("data-picture-id") && !element.querySelector("image"))
    {
      throw new Error("A picture is unavailable for image export.");
    }
    if (element.matches("[data-equation-error]") || element.querySelector('[data-equation-text][visibility="hidden"]'))
    {
      throw new Error("Formatted text is unavailable for image export.");
    }
    const object = element.cloneNode(true) as SVGElement;
    object.classList.remove("selected");
    object.removeAttribute("data-selected");
    for (const decoration of object.querySelectorAll(decorations)) { decoration.remove(); }
    drawing.append(object);
  }
  if (found.size !== selected.size || !found.size)
  {
    throw new Error("The selection changed before its image could be captured.");
  }
  // Retain selectors needed for style resolution, never the editor camera or gestures.
  for (const { name } of Array.from(copy.attributes))
  {
    if (name !== "class" && name !== "data-pins-visible") { copy.removeAttribute(name); }
  }
  copy.append(drawing);
  return svgClipboardImage(copy, () => drawing.getBBox());
}
