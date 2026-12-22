import type { Bounds, Snapshot } from "../types";
import type { PageInfo } from "../page-setup/types";

export interface PrintPreviewInfo
{
  session: string;
  document: Snapshot;
  page: PageInfo;
}
export interface PrintMeasurement { id: number; bounds: Bounds }
export interface PrintLayout { revision: string; left: number; top: number; scale: number }
