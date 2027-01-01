import { useId, useLayoutEffect, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { artworkLayer, colour, padLayer } from "./FootprintLayers";
import { belongs, copperContours, format, layerList, padView, stackLayers } from "./footprintDrawing";
import type { Geometry } from "./footprintDrawing";
import type { Footprint, Point } from "./types";
import "./footprintPreview.css";

export type { Geometry } from "./footprintDrawing";
type Origin = { point: Point; base: Point; move:(point:Point)=>void; disabled:boolean };
type Props = { footprint: Footprint; geometry?: Geometry | null; defaultNumbers?: boolean; fitSmdNumbers?: boolean; origin?:Origin };
type FootprintCommand =
  | { layer: string } | { inspect: number } | { move: Point }
  | "numbers" | "labels" | "board" | "measure";

export function FootprintPreview({footprint,geometry,defaultNumbers=false,fitSmdNumbers=false,origin}:Props)
{
  const [layer,setLayer] = useState("all");
  const [numbers,setNumbers] = useState(defaultNumbers);
  const [labels,setLabels] = useState(true);
  const [board,setBoard] = useState(false);
  const [selected,select] = useState(-1);
  const id = useId();
  const [revision,refit] = useState(0);
  const [svg,setSvg] = useState<SVGSVGElement | null>(null);
  const [bounds,setBounds] = useState<{x:number;y:number;width:number;height:number;revision:number}>();
  const [size,setSize] = useState<Point>([0,0]);
  useLayoutEffect(() => { select(-1); setLayer("all"); },[footprint.name]);
  useLayoutEffect(() => { refit(value => value + 1); },[footprint,geometry,board]);
  useLayoutEffect(() =>
  {
    if (!svg) { return; }
    const resize = () =>
    {
      const {width,height} = svg.getBoundingClientRect();
      setSize([width,height]);
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(svg);
    return () => observer.disconnect();
  },[svg]);

  function dispatch(command:FootprintCommand)
  {
    if (command === "measure")
    {
      const canvas = document.getElementById(id);
      if (!(canvas instanceof SVGSVGElement)) { return; }
      setSvg(canvas);
      const scene = canvas.querySelector<SVGGElement>("[data-origin-scene]") ?? canvas;
      const {x,y,width,height} = scene.getBBox();
      if (width || height) { setBounds({x,y,width,height,revision}); }
    }
    else if (command === "numbers") { setNumbers(value => !value); }
    else if (command === "labels") { setLabels(value => !value); }
    else if (command === "board") { setBoard(value => !value); }
    else if ("inspect" in command) { select(command.inspect); }
    else if ("layer" in command) { setLayer(command.layer); }
    else if (!origin?.disabled) { origin?.move(command.move); }
  }

  const {pads} = footprint;
  if (!pads.length && !geometry?.graphics.length && !geometry?.texts.length && !geometry?.zones.length) { return null; }
  const faces = stackLayers(pads).map(name => ({name,color:colour(name)}));
  const uncertain = pads.filter((pad,i) =>
  {
    if (pad.copper_faces?.length)
    {
      return copperContours(pad,layer).some(contour => padView(contour,undefined,layer).unknown);
    }
    return (layer === "all" || belongs(pad.layers,layer)) && padView(pad,geometry?.pads[i],layer).unknown;
  }).length;
  const drawing = {
    layer, artwork:geometry && artworkLayer(geometry,layer,labels),
    pads:pads.map((pad,index) => padLayer({pad,index,geometry,board,layer,numbers,fitSmdNumbers,selected:selected === index})),
  };
  return <Rsx<FootprintCommand> view="FootprintPreview" send={dispatch}
    snapshot={{
      id,revision,drawing,
      transform:geometry && board && !origin ? `translate(${geometry.translate}) rotate(${-geometry.rotate}) scale(${geometry.scale})` : undefined,
      bounds,size,layer,numbers,labels,board,selected,faces,uncertain,layers:layerList(geometry),
      origin:origin && {point:origin.point,base:origin.base,disabled:origin.disabled},
      pads:pads.map((pad,i) => ({number:pad.number,position:pad.position_mm.map(format),layers:pad.layers,
        shape:pad.shape,unresolved:!!pad.copper_faces?.length && !geometry?.pads[i]})),
      hint:drawing.pads[selected]?.hint,
      geometry:geometry && {translate:geometry.translate.map(format),rotate:format(geometry.rotate),
        scale:geometry.scale.map(format),texts:geometry.texts.length,zones:geometry.zones.length,
        warnings:geometry.warnings,groups:geometry.groups},
    }} />;
}
