import type { Point, TextAppearance } from "../types";
import type { TextFormat } from "../formatted-text/types";

export interface TextInsertionInfo
{
  session: string;
  at: Point;
  helpAvailable?: boolean;
  clipboardAvailable?: boolean;
  fileDialogsAvailable?: boolean;
  appearance?: TextAppearance;
  popupAvailable?: boolean;
  existing?: { body: string; textFormat: TextFormat };
}
export type TextInsertionAction = { type: "accept" | "acceptEquation"; body: string }
  | { type: "acceptStyled"; body: string; format: TextFormat; appearance: TextAppearance }
  | { type: "cancel" };

export interface TextEntryRange
{
  start: number;
  end: number;
  direction: "forward" | "backward" | "none";
}
