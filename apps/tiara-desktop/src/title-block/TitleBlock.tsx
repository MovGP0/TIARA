import { useId, useState } from "react";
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

const NATIVE_LINE = 1 / 6;
const POINT_MM = 25.4 / 72;
/** Approximate ascent, so that a label's or field's y addresses the top of its text. */
const ASCENT = 0.8;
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

function TemplateText({ font, x, y, text }: { font?: Font; x: number; y: number; text: string })
{
  const size = (font?.points ?? 10) * POINT_MM;
  return <text x={x} y={y + size * ASCENT} fontSize={size}
    fontFamily={font?.family || "sans-serif"} fill={font?.color ?? FALLBACK_INK}
    fontWeight={font?.bold ? "bold" : "normal"} fontStyle={font?.italic ? "italic" : "normal"}
    textDecoration={font?.underline ? "underline" : undefined} xmlSpace="preserve">{text}</text>;
}

/** The template content in template units, with explicit presentation attributes only. */
function TitleBlockContent({ layout, values }: { layout: Layout; values: string[] })
{
  const stroke = ink(layout);
  return <>
    {isDarkTemplate(layout) && <rect width={layout.width} height={layout.height} fill="#101318" />}
    {layout.frames.map((frame, index) =>
    {
      const strokeWidth = frame.weight * NATIVE_LINE;
      return <rect key={`frame-${index}`} x={frame.left} y={frame.top}
        width={Math.max(0, frame.right - frame.left)} height={Math.max(0, frame.bottom - frame.top)}
        fill="none" stroke={stroke} strokeWidth={strokeWidth} />;
    })}
    {layout.labels.map((label, index) =>
      <TemplateText key={`label-${index}`} font={layout.fonts[label.font]} x={label.x} y={label.y} text={label.text} />)}
    {layout.fields.map((field, index) =>
      <TemplateText key={`field-${index}`} font={layout.fonts[field.font]} x={field.x} y={field.y} text={values[index] ?? ""} />)}
  </>;
}

export function TitleBlockDrawing({ block, selected = false, onEdit, print = false, outsideGroup }: {
  block: Block; selected?: boolean; onEdit?: () => void; print?: boolean; outsideGroup?: boolean;
})
{
  const width = block.width * GRID;
  const height = block.height * GRID;
  const { layout } = block;
  const scaleX = layout.width > 0 ? width / layout.width : 1;
  const scaleY = layout.height > 0 ? height / layout.height : 1;
  const interactive = !print;
  return <g transform={`translate(${block.x * GRID} ${block.y * GRID})`}
    data-title-block-id={interactive ? block.id : undefined}
    data-outside-group={outsideGroup || undefined}
    data-title-block-error={block.error}
    data-title-block-selected={interactive && selected ? true : undefined}
    role="img" aria-label="Title block" pointerEvents="none">
    <g transform={`scale(${scaleX} ${scaleY})`}>
      <TitleBlockContent layout={layout} values={block.values} />
    </g>
    {interactive && selected && <rect className="selection-rectangle" width={width} height={height} />}
    {interactive && <rect width={width} height={height} fill="transparent" pointerEvents="all"
      onDoubleClick={onEdit ? (event) => { event.stopPropagation(); onEdit(); } : undefined} />}
  </g>;
}

const TEXT_LABELS = ["Title", "Subtitle", "Document No."];
const KIND_LABELS: Record<Exclude<FieldKind, "text">, string> = {
  size: "Size", revision: "Revision", date: "Date", page: "Sheet", pages: "Sheets",
};

function fieldLabels(fields: Field[]): string[]
{
  let text = 0;
  return fields.map((field) =>
  {
    if (field.kind !== "text") { return KIND_LABELS[field.kind]; }
    text += 1;
    return TEXT_LABELS[text - 1] ?? `Text ${text}`;
  });
}

const ALIGNMENTS: { value: number; label: string }[] = [
  { value: 0, label: "Free" },
  { value: 1, label: "Top left" },
  { value: 2, label: "Top right" },
  { value: 3, label: "Bottom left" },
  { value: 4, label: "Bottom right" },
];

export function TitleBlockDialog({ block, busy, error, onCommit, onClose }: {
  block: Block; busy: boolean; error?: string;
  onCommit: (values: string[], alignment: number) => void; onClose: () => void;
})
{
  const { layout } = block;
  const id = useId();
  const labels = fieldLabels(layout.fields);
  const [values, setValues] = useState(() => layout.fields.map((_, index) => block.values[index] ?? ""));
  const [alignment, setAlignment] = useState(ALIGNMENTS.some((option) => option.value === block.alignment) ? block.alignment : 0);
  const [validation, setValidation] = useState("");
  const tooLong = (index: number) => values[index] !== block.values[index] && values[index].length > layout.fields[index].limit;

  function submit()
  {
    const invalid = layout.fields.findIndex((_, index) => tooLong(index));
    if (invalid >= 0)
    {
      setValidation(`${labels[invalid]} allows at most ${layout.fields[invalid].limit} characters.`);
      return;
    }
    onCommit(values, alignment);
  }

  const dark = isDarkTemplate(layout);
  return <Dialog title="Title Block" className="title-block-dialog" busy={busy} error={validation || error || ""}
    helpAvailable={false} showHelp={false} onSubmit={submit} onCancel={onClose}>
    <div className="title-block-fields">
      {layout.fields.map((field, index) =>
      {
        const hint = `${id}-hint-${index}`;
        return <label key={index} className="dialog-field">{labels[index]}
          <input aria-label={labels[index]} value={values[index]} aria-invalid={tooLong(index) || undefined} aria-describedby={hint}
            onChange={(event) =>
            {
              const next = event.target.value;
              setValues((current) => current.map((value, at) => at === index ? next : value));
              setValidation("");
            }} />
          <span id={hint} className="title-block-count" aria-live="polite">{values[index].length}/{field.limit}</span>
        </label>;
      })}
    </div>
    <fieldset className="title-block-alignment">
      <legend>Position</legend>
      {ALIGNMENTS.map((option) =>
        <label key={option.value}><input type="radio" name={`${id}-alignment`} value={option.value}
          checked={alignment === option.value} onChange={() => setAlignment(option.value)} />{option.label}</label>)}
    </fieldset>
    <div className={`title-block-preview ${dark ? "title-block-preview-dark" : "title-block-preview-light"}`}
      role="img" aria-label="Title block preview">
      <svg viewBox={`0 0 ${Math.max(1, layout.width)} ${Math.max(1, layout.height)}`} preserveAspectRatio="xMidYMid meet">
        <rect width={layout.width} height={layout.height} fill={dark ? "#000000" : "#ffffff"} />
        <TitleBlockContent layout={layout} values={values} />
      </svg>
    </div>
  </Dialog>;
}
