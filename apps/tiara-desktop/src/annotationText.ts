import type { SheetNote } from "./types";

export function editableAnnotationText(note: SheetNote, native: boolean): boolean
{
  const mode = note.nativeText?.mode ?? (native ? undefined : 0);
  return note.kind === "Text" && !note.purpose && !note.marker &&
    (mode === 0 || mode === 3);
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
  const startMarker = "@ Configuration begin";
  const endMarker = ".@ Configuration end";
  // Native notes store hidden names together in one trailing paragraph.
  const last = lines.at(-1);
  if (last?.startsWith(startMarker) && last.endsWith(endMarker))
  {
    return lines.slice(0, -1);
  }
  const begin = lines.indexOf(startMarker);
  const end = begin < 0 ? -1 : lines.indexOf(endMarker, begin + 1);
  return end < 0 ? lines : [...lines.slice(0, begin), ...lines.slice(end + 1)];
}
