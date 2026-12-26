import type { DcTransferSettings } from "../analysis";

function isPotentiometer(name: string)
{
  return /^POT /i.test(name);
}

export function sweepInputs(sources: string[], nested: boolean)
{
  // FUN_010bdc50 excludes potentiometer types 0x24 and 0x6C from the nested sweep.
  return nested ? sources.filter(name => !isPotentiometer(name)) : sources;
}

export function restoreDcInputs(settings: DcTransferSettings, sources: string[], batch = false)
{
  const restored = structuredClone(settings);
  for (const key of ["main", "nested"] as const)
  {
    const sweep = restored[key];
    // The standalone dialog uses an empty input to disable the nested sweep.
    // Batch has a separate checkbox and remembers the selection independently.
    if (key === "nested" && !batch && !sweep.input) { continue; }
    const choices = sweepInputs(sources, key === "nested");
    const saved = sweep.input.toUpperCase();
    sweep.input = choices.find(name => name.toUpperCase() === saved) ?? choices[0] ?? "";
  }
  return restored;
}

export function sweepUnit(name: string)
{
  if (isPotentiometer(name)) { return "%"; }
  if (name === "TEMP") { return "°C"; }
  switch (name.charAt(0).toUpperCase())
  {
    case "V": return "V";
    case "I": return "A";
    case "R": return "Ω";
    default: return "";
  }
}
