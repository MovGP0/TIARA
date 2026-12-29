import type { Tool } from "./types";

export const drawingTools: { id: string; tool: Tool; name: string; native: boolean }[] = [
  { id: "mnWire", tool: "wire", name: "Wire", native: true },
  { id: "mnBus", tool: "bus", name: "Bus", native: false },
  { id: "mnInput", tool: "marker:Input", name: "Input marker", native: true },
  { id: "mnOutput", tool: "marker:Output", name: "Output marker", native: true },
  ...(["Line", "ArrowLinear", "ArrowRoundedCorner", "ArrowCircular", "Polygon", "Rectangle", "Ellipse", "Arc"] as const)
    .map((kind) => ({ id: `mn${kind}`, tool: `shape:${kind}` as Tool, name: kind.replace(/([a-z])([A-Z])/g, "$1 $2"), native: false })),
];

export function toolName(tool: Tool): string | undefined
{
  if (tool === "VG") { return "Place voltage generator"; }
  if (tool === "netLabel") { return "Net label · Click a pin or wire. Esc cancels."; }
  if (tool === "insertFault") { return "Insert fault · Click a component. Esc cancels."; }
  if (tool === "revertFault") { return "Revert fault · Click a highlighted component. Esc cancels."; }
  if (tool === "IG") { return "Place current generator"; }
  if (tool === "Speaker") { return "Place speaker"; }
  if (tool === "voltageProbe") { return "Voltage probe (Esc to exit)"; }
  if (tool === "note:Text") { return "Text: click to enter another text object; Escape cancels"; }
  if (tool === "zoomWindow") { return "Zoom window: click two corners or drag a box; Escape cancels"; }
  if (tool === "hideReconnect") { return "Hide/Reconnect: click a wire crossing; Escape cancels"; }
  if (tool === "optimizationTarget") { return "Optimization target: click a component; click blank space to clear"; }
  if (tool === "controlObject") { return "Control object: click a component; click blank space to clear"; }
  if (tool === "pastePicture") { return "Click to place the picture or press Esc to cancel"; }
  if (tool === "pasteSelection") { return "Click to place the selection or press Esc to cancel"; }
  const name = drawingTools.find((item) => item.tool === tool)?.name;
  if (tool === "shape:Polygon") { return "Polygon · Click vertices. Close at the first point, double-click or press Enter. Backspace undoes a point. Esc cancels."; }
  if (tool === "shape:Arc") { return "Arc · Click two points on different rows and columns. Esc cancels."; }
  if (tool.startsWith("shape:")) { return `${name} · Click the start and end points. Esc cancels.`; }
  return tool.startsWith("marker:") ? `${name}. Drag from the signal terminal to the reference terminal.` : name;
}
