import { GRID } from "../geometry";

export type MeasurementUnit = "mm" | "inch";

function sheetScale(unit: MeasurementUnit)
{
  const inch = unit === "inch";
  const suffix = inch ? "in" : "mm";
  const fromMm = (mm: number) => inch ? mm / 25.4 : mm;
  // Page Setup stores f32 millimetres. Avoid showing binary rounding noise
  // and never send formatted numbers back unless the user edits them.
  const input = (mm: number) => String(Number(fromMm(mm).toPrecision(7)));
  const formatter = new Intl.NumberFormat(undefined, { maximumFractionDigits: inch ? 4 : 2 });
  const display = (mm: number) => formatter.format(fromMm(mm));
  // Unscaled sheet coordinates are in points. Printing may separately fit the sheet to paper.
  const grid = (steps: number) => display(steps * GRID * 25.4 / 72);
  return { suffix, input, display, grid };
}

const scales = { inch: sheetScale("inch"), mm: sheetScale("mm") };
export function measurement(unit: MeasurementUnit) { return scales[unit]; }
