import type { SheetNote } from "./types";

export function editableAnnotationText(note: SheetNote, native: boolean): boolean
{
  return note.kind === "Text" && !note.purpose && !note.marker &&
    (native ? note.nativeText?.mode === 0 : (note.nativeText?.mode ?? 0) === 0);
}

/** Interpret configuration markers only for typed parameter text. */
export function annotationTextLines(note: SheetNote): string[]
{
  if (note.textFormat === "Tina")
  {
    return ["Formatted text renderer required."];
  }
  if (!note.text)
  {
    return [];
  }
  const lines = note.text.split(/\r?\n/);
  if (lines.at(-1) === "")
  {
    lines.pop();
  }
  if (note.kind !== "Text" || note.purpose !== "GlobalParameters")
  {
    return lines;
  }
  const begin = lines.indexOf("@ Configuration begin");
  const end = begin < 0 ? -1 : lines.indexOf(".@ Configuration end", begin + 1);
  return end < 0 ? lines : [...lines.slice(0, begin), ...lines.slice(end + 1)];
}
