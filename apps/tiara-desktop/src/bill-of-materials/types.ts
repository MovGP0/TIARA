export const materialFields = ["Label", "Value", "Footprint", "Parameter 1", "Parameter 2", "Parameter 3", "Parameter 4"] as const;
export const materialOrder = ["label", "value", "footprint", "parameter1", "parameter2", "parameter3", "parameter4"] as const;

export type BomHeadings = [string, string, string, string];
export const parameterDefaults = materialFields.slice(3);

/** Custom captions never change the stored parameter indexes or report sort keys. */
export function parameterHeadings(names?: BomHeadings)
{
  return parameterDefaults.map((fallback, index) => names?.[index]?.trim() ? names[index] : fallback);
}

export interface MaterialsSettings
{
  singleComponentPerLine: boolean;
  eliminateExtraCommas: boolean;
  includedFields: boolean[];
  orderBy: typeof materialOrder[number];
}

export interface MaterialsReport
{
  session: string;
  revision: string;
  sourceName: string;
  bomHeadings?: BomHeadings;
  settings: MaterialsSettings;
  grid: { headers: string[]; rows: string[][] };
  canExport: boolean;
  helpAvailable: boolean;
  error: string | null;
}
