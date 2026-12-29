import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { Dialog } from "../shared/Dialog";
import { BoardPrintArtwork, type Layers } from "./BoardPrintArtwork";
import { format } from "./rules";
import type { Layer, Layout } from "./types";
import "./board-print.css";

const papers = { A4: [210, 297], A3: [297, 420], Letter: [215.9, 279.4], Legal: [215.9, 355.6] };
type Paper = keyof typeof papers;
const defaults: Layers = { silk: true, assembly: true, copper: true, holes: true, outline: true, mirror: false };
const labels = {
  silk: "Silkscreen", assembly: "Assembly", copper: "Copper", holes: "Drill holes",
  outline: "Board outline", mirror: "Mirror horizontally",
};
const size = (w: number, h: number) => format(w) + " × " + format(h) + " mm";

export function BoardPrint({ layout, name, onClose }: { layout: Layout; name: string; onClose: () => void })
{
  const [side, setSide] = useState<Layer>("front");
  const [faces, setFaces] = useState({ front: defaults, back: defaults });
  const [paper, setPaper] = useState<Paper>("A4");
  const [landscape, setLandscape] = useState(layout.width > layout.height);
  const [scale, setScale] = useState("100");
  const [mono, setMono] = useState(false);
  const [detail, setDetail] = useState(true);
  const [failure, setFailure] = useState("");
  const [bounds, setBounds] = useState({ width: 0, height: 0, empty: true });
  const svg = useRef<SVGSVGElement>(null);
  const layers = faces[side];
  const pageWidth = papers[paper][landscape ? 1 : 0], pageHeight = papers[paper][landscape ? 0 : 1];
  const valid = Number(scale) >= 1 && Number(scale) <= 2000;
  const factor = valid ? Number(scale) / 100 : 1;
  const width = layout.width * factor, height = layout.height * factor;
  const unplaced = layout.parts.filter(p => !p.at).length;

  // The board is centred on the physical page. Include any artwork extending
  // beyond its edges in the fit check, without shifting the registration.
  useLayoutEffect(() =>
  {
    const artwork = svg.current!.querySelector<SVGGElement>("[data-artwork]")!;
    const box = artwork.getBBox();
    const extraX = Math.max(0, -box.x, box.x + box.width - layout.width);
    const extraY = Math.max(0, -box.y, box.y + box.height - layout.height);
    setBounds({ width: layout.width + 2 * extraX, height: layout.height + 2 * extraY, empty: !box.width && !box.height });
    setFailure("");
  }, [layout, layers, side]);

  const maximum = Math.min(2000, 100 * Math.min((pageWidth - 10) / bounds.width, (pageHeight - 10) / bounds.height));
  const invalid = bounds.empty ? "Select at least one layer with printable geometry on this side."
    : !valid ? "Enter a print scale from 1 to 2000 percent."
    : Number(scale) > maximum ? "The artwork exceeds the paper with a 5 mm margin. Choose a larger sheet or reduce the scale."
    : "";
  const style = {
    "--paper-width": pageWidth + "mm", "--paper-height": pageHeight + "mm",
    "--paper-ratio": pageWidth / pageHeight, "--relative-width": width / pageWidth * 100 + "%",
    "--relative-height": height / pageHeight * 100 + "%",
    "--detail-scale": Math.min(1, layout.width / bounds.width, layout.height / bounds.height),
  } as CSSProperties;

  function print()
  {
    if (invalid) { return; }
    try { setFailure(""); window.print(); }
    catch (why) { setFailure("Cannot open the print dialog. " + String(why)); }
  }

  return <Dialog title="Print PCB" className="pcb-print" busy={false} showHelp={false} helpAvailable={false}
    error={invalid || failure} onCancel={onClose} onSubmit={print} initialFocus="select" submitDisabled={!!invalid}
    cancelLabel="Close" submitLabel="Print…" onKeyDown={event =>
    {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p")
      {
        event.preventDefault();
        if (!event.repeat) { print(); }
      }
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); }
    }}>
    <style media="print">{"@page { size: " + pageWidth + "mm " + pageHeight + "mm; margin: 0; }"}</style>
    <section className="pcb-print-view" style={style}>
      <div className="pcb-print-heading">
        <strong>{name}</strong>
        <button type="button" aria-pressed={detail} onClick={() => setDetail(true)}>Board detail</button>
        <button type="button" aria-pressed={!detail} onClick={() => setDetail(false)}>Full page</button>
      </div>
      <div className="pcb-print-stage" data-detail={detail}>
        <div className="pcb-print-page">
          <svg ref={svg} role="img" aria-label="PCB print preview" xmlns="http://www.w3.org/2000/svg"
            width={width + "mm"} height={height + "mm"} viewBox={"0 0 " + layout.width + " " + layout.height}>
            <BoardPrintArtwork layout={layout} side={side} layers={layers} mono={mono} />
          </svg>
        </div>
      </div>
      <div className="pcb-print-size" role="status">
        <span>Board · {size(layout.width, layout.height)}</span>
        <strong>{valid ? "Printed · " + size(width, height) : "Invalid scale"}</strong>
      </div>
      <small>Print at 100% in the system dialog. Match the paper and orientation, and turn off fit to page and headers.</small>
    </section>
    <section className="pcb-print-controls" onChange={() => setFailure("")}>
      <label>Board side<select value={side} onChange={event => setSide(event.target.value as Layer)}>
        <option value="front">Front</option><option value="back">Back</option>
      </select></label>
      <div className="pcb-print-layers" role="group" aria-label="Output layers">
        {(Object.keys(labels) as (keyof Layers)[]).map(key =>
          <label key={key}><input type="checkbox" checked={layers[key]} onChange={event =>
            setFaces({ ...faces, [side]: { ...layers, [key]: event.target.checked } })} />{labels[key]}</label>)}
      </div>
      <label><input type="checkbox" checked={mono} onChange={event => setMono(event.target.checked)} />Monochrome</label>
      {layers.assembly && <small>{side === "front" ? "Dashed outlines show pad envelopes where package artwork is missing."
        : "Back assembly shows back artwork and text. All packages are front-mounted."}</small>}
      {!!unplaced && <small className="pcb-print-warning">{unplaced} unplaced component{unplaced === 1 ? "" : "s"} omitted.</small>}
      <hr />
      <div className="pcb-print-settings">
        <label>Paper<select value={paper} onChange={event => setPaper(event.target.value as Paper)}>
          {Object.keys(papers).map(item => <option key={item}>{item}</option>)}
        </select></label>
        <label>Orientation<select value={landscape ? "landscape" : "portrait"} onChange={event => setLandscape(event.target.value === "landscape")}>
          <option value="portrait">Portrait</option><option value="landscape">Landscape</option>
        </select></label>
      </div>
      <small>{size(pageWidth, pageHeight)} · 5 mm margin</small>
      <div className="pcb-print-settings">
        <label>Scale (%)<input type="number" step="any" min={1} max={2000} value={scale} onChange={event => setScale(event.target.value)} /></label>
        <div>
          <button type="button" onClick={() => setScale("100")}>1:1</button>
          <button type="button" disabled={bounds.empty || maximum < 1} onClick={() => setScale(String(Math.floor(maximum)))}>Fit page</button>
        </div>
      </div>
    </section>
  </Dialog>;
}
