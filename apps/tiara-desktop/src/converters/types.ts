import type { Snapshot } from "../types";

export interface ConverterContext { session: string; revision: number }
export interface ConverterFilters
{
  values: [string, string, string, string, string, string];
  topology: "buck" | "boost" | "buckBoost" | "inverting";
  manufacturer: string;
  automotive: boolean;
  pmbus: boolean;
}
export interface ConverterRow
{
  manufacturer: string; name: string; topology: ConverterFilters["topology"];
  inputVoltage: string; outputVoltage: string; outputCurrent: string; frequency: string;
}
export interface ConverterInfo
{
  context: ConverterContext;
  filters: ConverterFilters;
  manufacturers: string[];
  rows: ConverterRow[];
  selectedRow: number | null;
  missingExample: string | null;
  status: string;
  error: string | null;
}
export type ConverterAction =
  | { type: "open" }
  | { type: "search" | "openSelected" | "cancel"; context: ConverterContext; filters: ConverterFilters }
  | { type: "select"; context: ConverterContext; filters: ConverterFilters; row: number }
  | { type: "missingDecision"; context: ConverterContext; download: boolean };
export interface ConverterReply { info: ConverterInfo | null; document: Snapshot | null; notice: string | null }
