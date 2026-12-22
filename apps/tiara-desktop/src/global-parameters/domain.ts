import type { ParameterRow } from "./types";

export function parameterNameIsLocked(name: string, lockedNames: string[]): boolean
{
  const asciiFold = (value: string) => value.replace(/[A-Z]/g, (letter) => letter.toLowerCase());
  return lockedNames.some((locked) => asciiFold(locked) === asciiFold(name));
}

export function insertParameterRow(rows: ParameterRow[], selected: number, id: string)
{
  const index = Math.min(rows.length, Math.max(0, selected + 1));
  return { rows: [...rows.slice(0, index), { id, name: "", value: "", visible: true }, ...rows.slice(index)], selected: index };
}

export function deleteParameterRow(rows: ParameterRow[], selected: number)
{
  if (rows.length <= 1)
  {
    return { rows, selected: 0 };
  }
  const index = Math.max(0, Math.min(selected, rows.length - 1));
  return { rows: rows.filter((_, row) => row !== index), selected: Math.min(index, rows.length - 2) };
}
