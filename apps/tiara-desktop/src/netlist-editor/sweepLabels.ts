import { engineeringReading } from "../analysis-results/axes";

// The solver keeps raw SI values in the table. Model axes retain the
// authored family and parameter, for example "R film(RSH)" or "D D1(IS)".
const units = new Map<string, string>();
for (const [unit, keys] of [
  ["A", "IS JS ISE ISC IKF IKR IBV IB IT IH"],
  ["V", "VTO PHI VJ PB BV VB VRB VAF VAR VJE VJC VJS VT VH"],
  ["Ω", "R RES RON ROFF RD RS RG RB RC RE RBM"],
  ["Ω/□", "RSH"],
  ["F", "CAP CJO CJ0 CJ CJE CJC CJS CGS CGD CBD CBS"],
  ["H", "IND"],
  ["m", "LENGTH DIA DEFL DEFW W L SHORT NARROW DEL THICK TOX LD"],
  ["m²", "CSECT"],
  ["s", "TT TF TR"],
  ["K⁻¹", "TC1 TRS TRS1 TRC TRC1 TRB TRB1 TRE TRE1 TRM1 TIRB1 TBF1 TBR1"],
  ["K⁻²", "TC2 TRS2 TRC2 TRB2 TRE2 TRM2 TIRB2 TBF2 TBR2"],
  ["V/K", "TCV TBV1 VTOTC"],
  ["eV", "EG"],
  ["%/K", "TCE BETATCE"],
  ["°C", "TNOM TREF"],
  ["A/V²", "KP BETA"],
  ["cm²/(V·s)", "UO"],
  ["√V", "GAMMA"],
  ["V⁻¹", "LAMBDA"],
  ["F/m", "CGSO CGDO CGBO CJSW CAPSW"],
])
{
  for (const key of keys.split(" ")) { units.set(key, unit); }
}

function unit(name: string)
{
  const model = /^(\S+) \S+\((\w+)\)$/.exec(name.toUpperCase());
  if (!model) { return name === "TEMP" ? "°C" : /^i/i.test(name) ? "A" : /^r/i.test(name) ? "Ω" : "V"; }
  const [, family, field] = model;
  if (family !== "D" && (field === "CJ" || field === "COX")) { return "F/m²"; }
  if ((family === "NMOS" || family === "PMOS") && field === "JS") { return "A/m²"; }
  return units.get(field) ?? "";
}

export function axisLabel(name: string)
{
  const suffix = unit(name);
  return suffix ? name + " (" + suffix + ")" : name;
}

export function curveLabel(name: string, exact = false)
{
  return name.replace(/\[([^=\]]+)=([^ \]]+)/, (_, source: string, value: string) =>
  {
    const suffix = unit(source);
    const reading = !suffix ? value : exact || suffix === "°C" ? value + " " + suffix : engineeringReading(Number(value), suffix);
    return "[" + source + " = " + reading;
  });
}
