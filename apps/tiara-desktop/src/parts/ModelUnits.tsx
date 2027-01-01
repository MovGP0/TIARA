import { Rsx } from "../instruments/Rsx";
import { find, parse, put } from "./footprintRecord";

const units = { mm: 1, in: 25.4, mil: 0.0254 };
export type Distance = keyof typeof units;
export type ModelControls = {
  unit: Distance; changeUnit: (unit: Distance) => void; sourceMm?: number;
  convert: (text: string, sourceMm: number) => void;
  replace: () => void; bytes?: number;
};

export function distance(mm: number, unit: Distance)
{
  return Number((mm/units[unit]).toPrecision(12));
}

export function millimetres(value:number, unit:Distance)
{
  return value*units[unit];
}

type Props = { controls: ModelControls; text: string; change: (text:string) => void };

export function resize(text: string, factor: number)
{
  const record = parse(text);
  return [1,2,3].reduce((source,i) => {
    const key = ["scale","xyz",i];
    const scale = Number(find(record,key)?.value ?? 1);
    return put(source,key,String(Number((scale*factor).toPrecision(15))));
  },text);
}

type UnitCommand = { type: "Replace" } | { type: "Change"; unit: Distance }
  | { type: "Convert"; next: number; factor: number } | { type: "Offset"; axis: number; value: number | null };

export function ModelUnits({ controls: c, text, change }: Props)
{
  const record = parse(text);
  const legacy = !!find(record, ["at"]);
  const offset = (axis: number) => [legacy ? "at" : "offset", "xyz", axis + 1];
  function send(command: UnitCommand) {
    switch (command.type) {
      case "Replace": c.replace(); break;
      case "Change": c.changeUnit(command.unit); break;
      case "Convert": c.convert(resize(text, command.factor), command.next); break;
      case "Offset": change(put(text, offset(command.axis), command.value == null ? '""' : String(command.value))); break;
    }
  }
  return <Rsx view="ModelUnitsView" send={send} snapshot={{
    path: find(record, [1])?.value ?? "", legacy, unit: c.unit, sourceMm: c.sourceMm, bytes: c.bytes?.toLocaleString(),
    scale: [1,2,3].map(i => Number(find(record, ["scale","xyz",i])?.value ?? 1)),
    offsets: [0,1,2].map(axis => {
      const raw = find(record, offset(axis))?.value ?? "0";
      return raw ? Number(raw) : null;
    }),
  }} />;
}
