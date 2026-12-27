import type { EquationText } from "../formatted-text/types.ts";
import type { SheetNote, TextProperties } from "../types.ts";

type Style = SheetNote["nativeText"] | TextProperties;
export const defaultProperties: TextProperties = {
  fontFamily: "Arial", fontSize: 10, fontColor: 0, fontStyle: 0,
  ratios: [70, 10, 70, 10, 20, 10],
};

/** Native colors are Windows COLORREF values. System palette indexes use the theme fallback. */
export function textColor(value: number): string | null
{
  return (value >>> 24) === 0 ? `rgb(${value & 255}, ${(value >>> 8) & 255}, ${(value >>> 16) & 255})` : null;
}

export function colorInput(value: number): string
{
  return "#" + [0, 8, 16].map(shift => ((value >>> shift) & 255).toString(16).padStart(2, "0")).join("");
}

export function colorRef(css: string): number
{
  if (!/^#[a-f\d]{6}$/i.test(css)) { throw new Error("Choose an RGB color."); }
  return Number.parseInt(css.slice(5) + css.slice(3, 5) + css.slice(1, 3), 16);
}

export function textFont(properties?: Style, background?: number | null)
{
  if (!properties && background != null && textColor(background))
  {
    // Default draft ink follows the theme unless a custom fill covers the sheet.
    const [red, green, blue] = [0, 8, 16].map(shift =>
    {
      const component = ((background >>> shift) & 255) / 255;
      return component <= 0.04045 ? component / 12.92 : ((component + 0.055) / 1.055) ** 2.4;
    });
    const luminance = red * 0.2126 + green * 0.7152 + blue * 0.0722;
    properties = { ...defaultProperties, fontColor: luminance > 0.179 ? 0 : 0xffffff };
  }
  return properties && {
    family: properties.fontFamily, bold: !!(properties.fontStyle & 1), italic: !!(properties.fontStyle & 2),
    underline: !!(properties.fontStyle & 4), strikeout: !!(properties.fontStyle & 8), color: textColor(properties.fontColor),
  };
}

export function annotationScale(properties?: Style): number
{
  return properties?.fontSize ? properties.fontSize * (4 / 3) / 11 : 1;
}

export function styledEquation(content: EquationText, properties?: Style): EquationText
{
  const ratios = properties?.ratios;
  if (!ratios || ratios.length !== 6 || ratios.some((value, i) => !Number.isInteger(value) || value > 500 || value < (i === 0 || i === 2 ? 1 : 0))) { return content; }
  const [exponentSize, exponentOverlap, indexSize, indexOverlap, fractionDistance, specialOverlap] = ratios.map(value => value / 100);
  return { ...content, exponentSize, exponentOverlap, indexSize, indexOverlap, fractionDistance, specialOverlap };
}
