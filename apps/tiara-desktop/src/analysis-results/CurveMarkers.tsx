import { Rsx } from "../instruments/Rsx";
import type { CurveStyle } from "./presentation";
import { markerGeometry } from "./markerGeometry";

interface Props
{
  segments: [number, number][][];
  style: CurveStyle;
  box: [number, number, number, number];
}

export function markerSnapshot({ segments, style, box }: Props)
{
  const { markers } = style;
  if (!markers?.marker) { return; }
  const { points, radius } = markerGeometry(segments, markers, box);
  return points.length ? { points, radius, kind: markers.marker, width: style.lineWidth } : undefined;
}

export function CurveMarkers(props: Props)
{
  const snapshot = markerSnapshot(props);
  return snapshot ? <Rsx svg view="CurveMarkers" snapshot={snapshot} /> : null;
}
