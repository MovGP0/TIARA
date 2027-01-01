import { memo_menu } from "../wasm.ts";

// TIARA menu definition. Handler names and addresses are optional navigation metadata.
export interface TextMenuReference
{
  readonly id: string; readonly caption: string; readonly label: string;
  readonly accelerator?: number; readonly shortcut?: string; readonly separator?: boolean;
  readonly handler?: string; readonly address?: string; readonly children?: readonly TextMenuReference[];
}
export const textMenuReference: readonly TextMenuReference[] = JSON.parse(memo_menu(JSON.stringify(null))).items;
