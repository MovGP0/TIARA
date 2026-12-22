import type { Point } from "../types";
import type { TextFormat } from "../formatted-text/types";

export interface TextInsertionInfo
{
  session: string;
  at: Point;
  helpAvailable?: boolean;
  clipboardAvailable?: boolean;
  fileDialogsAvailable?: boolean;
  existing?: { body: string; textFormat: TextFormat };
}
export type TextInsertionAction = { type: "accept" | "acceptEquation"; body: string } | { type: "cancel" };

export interface TextEntryRange
{
  start: number;
  end: number;
  direction: "forward" | "backward" | "none";
}
