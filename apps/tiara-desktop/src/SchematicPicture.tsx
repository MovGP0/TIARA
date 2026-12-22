import { useEffect, useState } from "react";
import { readSchematicPicture } from "./bridge";
import { GRID } from "./geometry";
import type { SheetPicture } from "./types";

function dataUrl(bytes: ArrayBuffer, type: string): Promise<string>
{
  return new Promise((resolve, reject) =>
  {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("The schematic picture preview could not be read."));
    reader.readAsDataURL(new Blob([bytes], { type }));
  });
}

export function SchematicPicture({ picture, owner, pending = false, selected = false, selection }: { picture: SheetPicture; owner?: string; pending?: boolean; selected?: boolean; selection?: number })
{
  const [preview, setPreview] = useState<{ url: string } | { error: string }>();
  const { id, media, background } = picture;
  const width = picture.width * GRID;
  const height = picture.height * GRID;
  const inset = picture.inset * GRID;
  useEffect(() =>
  {
    setPreview(undefined);
    if (!media || !owner) { return; }
    let active = true;
    void readSchematicPicture(owner, id, pending, selection)
      .then((bytes) => dataUrl(bytes, media === "gif" ? "image/gif" : "image/png"))
      .then((url) => { if (active) { setPreview({ url }); } })
      .catch((reason) => { if (active) { setPreview({ error: String(reason) }); } });
    return () => { active = false; };
  }, [id, media, owner, pending, selection, width, height, inset, background]);
  const strokeWidth = picture.borderWidth * GRID;
  const error = preview && "error" in preview ? preview.error
    : !media || !owner ? "This schematic picture format cannot be displayed here." : undefined;
  return <g transform={`translate(${picture.x * GRID} ${picture.y * GRID})`} data-picture-id={pending ? undefined : id}
    data-picture-selected={selected || undefined}
    data-picture-placement={pending || undefined} opacity={pending ? 0.72 : undefined}
    role="img" aria-label={pending ? "Pasted picture preview" : "Schematic picture"} pointerEvents="none">
    {error && <title>{error}</title>}
    {picture.background && <rect width={width} height={height} fill={picture.background} />}
    {preview && "url" in preview && <image href={preview.url} x={inset} y={inset}
      width={width - inset * 2} height={height - inset * 2} preserveAspectRatio="none"
      onError={() => setPreview({ error: "The schematic picture image could not be decoded." })} />}
    {picture.border && <rect x={strokeWidth / 2} y={strokeWidth / 2}
      width={width - strokeWidth} height={height - strokeWidth}
      fill="none" stroke={picture.border} strokeWidth={strokeWidth} />}
    {error && <g aria-label="Picture unavailable">
      <rect width={width} height={height} fill="none" stroke="var(--muted)" strokeDasharray="4 3" />
      <text x="4" y={Math.min(14, height / 2)} fill={picture.background ? "#222" : "var(--text)"}
        fontSize={Math.min(11, width / 10, height / 3)}>Picture unavailable</text>
    </g>}
    {selected && <rect className="selection-rectangle" width={width} height={height} />}
    {!pending && <rect width={width} height={height} fill="transparent" pointerEvents="all" />}
  </g>;
}
