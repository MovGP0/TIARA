import type { TextAppearance } from "../types.ts";
import type { TextInsertionInfo } from "./types.ts";

const key = "tiara.text.frame.v1";
interface Frame
{
  border: TextAppearance["border"];
  opaque: boolean;
  color: number;
}

function savedFrame(): Frame | undefined
{
  try
  {
    const value = JSON.parse(localStorage.getItem(key) ?? "null");
    if (value && ["none", "solid", "dotted"].includes(value.border) && typeof value.opaque === "boolean" &&
      Number.isInteger(value.color) && value.color >= 0 && value.color <= 0xffffff) { return value; }
  }
  catch { /* Private sessions can disable storage. */ }
}

export function startAppearance(initial: TextInsertionInfo)
{
  const saved = savedFrame();
  let appearance: TextAppearance = initial.appearance ?? { border: "none", background: null, popup: false };
  if (initial.appearance && !initial.existing && saved)
  {
    const background = saved.opaque ? saved.color : null;
    if (saved.border !== appearance.border || background !== appearance.background)
    {
      appearance = { ...appearance, border: saved.border, background };
    }
  }
  return { appearance, color: appearance.background ?? saved?.color ?? 0xffffff };
}

/** Closing either way remembers only the frame preference. The note stays owned by the sheet. */
export function rememberFrame(appearance: TextAppearance, color: number)
{
  try
  {
    localStorage.setItem(key, JSON.stringify({ border: appearance.border, opaque: appearance.background !== null, color }));
  }
  catch { /* The document can still be saved when preferences are unavailable. */ }
}
