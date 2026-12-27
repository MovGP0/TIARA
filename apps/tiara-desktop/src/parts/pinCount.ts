import type { Field, FootprintComparison } from "./types";

function plural(count: number, word: string)
{
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

// Catalogue metadata is advisory. Only the exact pin mapping identifies copper lands.
export function pinCountNote(fields: Field[], check: FootprintComparison["check"]): string | null
{
  const values = fields.filter(f => f.name === "Pin Count")
    .map(f => f.value.trim()).filter(value => value && value !== "~");
  if (!values.length) { return null; }
  if (values.length > 1) { return "Multiple Pin Count values. Check the catalogue entry."; }

  const text = values[0]!;
  const declared = /^[0-9]+$/.test(text) ? Number(text) : Number.NaN;
  if (!Number.isSafeInteger(declared) || declared < 1)
  {
    return "Pin Count must be a positive whole number. Check the catalogue entry.";
  }
  if (declared === check.pin_numbers) { return null; }

  const label = `Catalogue Pin Count ${declared}`;
  if (!check.mapping) { return `${label} differs from the symbol. Pad mapping is incomplete.`; }
  const lands = check.mapping.reduce((sum, group) => sum + group.indices.length, 0);
  const external = check.external_pins?.length ?? 0;
  if (declared === lands && lands > check.copper_numbers)
  {
    return `${label} matches the ${lands} copper lands across ${plural(check.copper_numbers, "pad number")}.`;
  }
  if (external && declared === check.copper_numbers)
  {
    return `${label} matches the PCB pad numbers. The symbol also has ${plural(external, "off-board pin")}.`;
  }
  return `${label} differs from the symbol. Check the catalogue entry against ${plural(lands, "copper land")}`
    + (external ? ` and ${plural(external, "off-board pin")}.` : ".");
}
