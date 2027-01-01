import { netlistMenuCatalog } from "../wasm.ts";

// TIARA menu definition. Handler names and addresses are optional navigation metadata.
export interface NetlistMenuReference
{
  readonly id: string; readonly caption: string; readonly label: string;
  readonly accelerator?: number; readonly shortcut?: string; readonly separator?: boolean;
  readonly handler?: string; readonly address?: string; readonly children?: readonly NetlistMenuReference[];
}
export const netlistMenuReference: readonly NetlistMenuReference[] = JSON.parse(netlistMenuCatalog());
