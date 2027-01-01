import { useId, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { GRID } from "../geometry";
import "./title-block.css";

/** Mirrors `tiara_circuit::title_block::FieldKind` (serde camelCase). */
export type FieldKind = "text" | "size" | "revision" | "date" | "page" | "pages";

/** Mirrors `tiara_circuit::title_block` serde output. Distances are template units. */
export type Font = { family: string; points: number; color: string; bold: boolean; italic: boolean; underline: boolean };
/** `weight` is in native drawing units. */
export type Frame = { weight: number; left: number; top: number; right: number; bottom: number };
export type Label = { font: number; x: number; y: number; text: string };
export type Field = { font: number; x: number; y: number; limit: number; kind: FieldKind };
export type Layout = { fonts: Font[]; frames: Frame[]; labels: Label[]; fields: Field[]; width: number; height: number };

/** Placement is in grid squares. A template unit is six native units. `values` follow `layout.fields`. */
export type Block = { id: number; x: number; y: number; width: number; height: number; layout: Layout; values: string[]; alignment: number; error?: string };

const FALLBACK_INK = "#000000";

function ink(layout: Layout): string
{
  return layout.fonts[0]?.color ?? FALLBACK_INK;
}

function luminance(color: string): number
{
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color.trim())?.[1];
  if (!hex) { return 0; }
  const full = hex.length === 3 ? [...hex].map((digit) => digit + digit).join("") : hex;
  const rgb = Number.parseInt(full, 16);
  return (0.2126 * ((rgb >>> 16) & 255) + 0.7152 * ((rgb >>> 8) & 255) + 0.0722 * (rgb & 255)) / 255;
}

/** A template drawn in light ink is meant for a dark sheet. */
export function isDarkTemplate(layout: Layout): boolean
{
  return luminance(ink(layout)) > 0.5;
}

export function TitleBlockDrawing({ block, selected = false, onEdit, print = false, outsideGroup }: {
  block: Block; selected?: boolean; onEdit?: () => void; print?: boolean; outsideGroup?: boolean;
})
{
  return <Rsx svg view="TitleBlockDrawing" snapshot={{
    block, selected, print, outsideGroup, grid: GRID, dark: isDarkTemplate(block.layout), editable: !!onEdit,
  }} send={() => onEdit?.()} />;
}

type TitleCommand = "Clear" | { Invalid: string } | { Commit: { values: string[]; alignment: number } };

export function TitleBlockDialog({ block, busy, error, onCommit, onClose }: {
  block: Block; busy: boolean; error?: string;
  onCommit: (values: string[], alignment: number) => void; onClose: () => void;
})
{
  const id = useId();
  const [sequence, submit] = useState(0);
  const [validation, setValidation] = useState("");
  function send(command: TitleCommand) {
    if (command === "Clear") setValidation("");
    else if ("Invalid" in command) setValidation(command.Invalid);
    else onCommit(command.Commit.values, command.Commit.alignment);
  }
  return <Dialog title="Title Block" className="title-block-dialog" busy={busy} error={validation || error || ""}
    helpAvailable={false} showHelp={false} onSubmit={() => submit(value => value + 1)} onCancel={onClose}>
    <Rsx key={block.id} view="TitleBlockDialog" snapshot={{ id, sequence, block, dark: isDarkTemplate(block.layout) }} send={send} />
  </Dialog>;
}
