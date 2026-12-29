import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { PictureProperties, PicturePropertyInfo } from "../types";

interface Props
{
  info: PicturePropertyInfo;
  busy: boolean;
  onHelp: () => Promise<void>;
  onSubmit: (properties: PictureProperties) => Promise<string | null>;
  onCancel: () => void;
}

// TColor stores explicit colors in Windows COLORREF byte order.
function colorValue(color: number): string
{
  return `#${[color & 255, (color >>> 8) & 255, (color >>> 16) & 255].map((byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}

function nativeColor(color: string): number
{
  const rgb = Number.parseInt(color.slice(1), 16);
  return ((rgb & 255) << 16) | (rgb & 0x00ff00) | (rgb >>> 16);
}

export function PicturePropertiesDialog({ info, busy, onHelp, onSubmit, onCancel }: Props)
{
  const initial = info.properties;
  const initialWidth = String(initial.scale[0] * 100);
  const initialHeight = String(initial.scale[1] * 100);
  const [width, setWidth] = useState(initialWidth);
  const [height, setHeight] = useState(initialHeight);
  const [borderWidth, setBorderWidth] = useState(String(initial.appearance.borderWidth));
  const [border, setBorder] = useState(initial.appearance.border);
  const [background, setBackground] = useState(initial.appearance.background);
  const [actionLink, setActionLink] = useState(initial.actionLink);
  const [error, setError] = useState("");
  const help = () => { if (!busy && info.helpAvailable) { void onHelp().catch((reason) => setError(String(reason))); } };

  function submit()
  {
    const scale: [number, number] = [width === initialWidth ? initial.scale[0] : Number(width) / 100,
      height === initialHeight ? initial.scale[1] : Number(height) / 100];
    if (scale.some((dimension) => !Number.isFinite(dimension) || dimension <= 0))
    {
      setError("Enter a positive percentage for each dimension.");
      return;
    }
    const thickness = Number(borderWidth);
    if (borderWidth.trim() === "" || !Number.isInteger(thickness) || thickness < 0 || thickness > 128)
    {
      setError("Enter a whole number for border thickness.");
      return;
    }
    void onSubmit({ scale, appearance: { border, background, borderWidth: thickness }, actionLink })
      .then((why) => setError(why ?? ""));
  }

  return <Dialog title="Picture Properties" className="picture-properties-dialog" busy={busy} error={error} helpAvailable={info.helpAvailable}
    onSubmit={submit} onCancel={onCancel} onHelp={help}>
    <label className="dialog-field">Width (% of original)<input type="number" step="any" disabled={!info.canScale}
      value={width} onChange={(event) => { setWidth(event.target.value); setError(""); }} /></label>
    <label className="dialog-field">Height (% of original)<input type="number" step="any" disabled={!info.canScale}
      value={height} onChange={(event) => { setHeight(event.target.value); setError(""); }} /></label>
    <label className="dialog-field">Border thickness<input type="number" step="1" min="0" max="128" value={borderWidth}
      onChange={(event) => { setBorderWidth(event.target.value); setError(""); }} /></label>
    <label className="dialog-field">Border color<input type="color" disabled={border === null}
      value={border === initial.appearance.border && info.borderColor ? info.borderColor : colorValue(border ?? 0)}
      onChange={(event) => setBorder(nativeColor(event.target.value))} /></label>
    <label className="dialog-field">No border<input type="checkbox" checked={border === null}
      onChange={(event) => setBorder(event.target.checked ? null : initial.appearance.border ?? 0)} /></label>
    <label className="dialog-field">Background color<input type="color" disabled={background === null}
      value={background === initial.appearance.background && info.backgroundColor ? info.backgroundColor : colorValue(background ?? 0xffffff)}
      onChange={(event) => setBackground(nativeColor(event.target.value))} /></label>
    <label className="dialog-field">No background<input type="checkbox" checked={background === null}
      onChange={(event) => setBackground(event.target.checked ? null : initial.appearance.background ?? 0xffffff)} /></label>
    <label className="dialog-field">Action link<input value={actionLink} maxLength={254} placeholder="https://example.org"
      onChange={(event) => { setActionLink(event.target.value); setError(""); }} /></label>
    <small>Double-click the picture to open a web link. Local files and commands cannot be opened.</small>
  </Dialog>;
}
