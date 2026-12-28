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

export function ModelUnits({ controls: c, text, change }: Props)
{
  const record = parse(text);
  const path = find(record,[1])?.value ?? "";
  const legacy = !!find(record,["at"]);
  const nativeMm = /\.(wrl|vrml)$/i.test(path) ? 2.54 : /\.stl$/i.test(path) ? 1 : undefined;
  const sourceMm = c.sourceMm ?? nativeMm;
  const scale = [1,2,3].map(i => Number(find(record,["scale","xyz",i])?.value ?? 1));

  // A unitless file has no independent unit field in KiCad. Store the
  // conversion exactly once in the existing scale, preserving axis ratios.
  function convert(next: number)
  {
    if (!sourceMm || next === sourceMm) { return; }
    c.convert(resize(text,next/sourceMm),next);
  }

  return <>
    <div className="fe-wide fe-replace">
      <button type="button" onClick={c.replace}>Replace file…</button>
      {c.bytes !== undefined ? <span>Embedded · {c.bytes.toLocaleString()} bytes</span>
        : <span>Keep position, scale and rotation</span>}
    </div>
    {/\.(stl|skp)$/i.test(path) && <p>KiCad may not display this format. The original file stays embedded when attached.</p>}
    <label>Distance units
      <select aria-label="Distance units" value={c.unit} onChange={event => c.changeUnit(event.target.value as Distance)}>
        <option value="mm">Millimetres</option><option value="in">Inches</option><option value="mil">Mils</option>
      </select>
    </label>
    {nativeMm ? <label>Source units
      <select aria-label="Source units" value={sourceMm} disabled={!scale.every(n => Number.isFinite(n) && n > 0)}
        onChange={event => convert(Number(event.target.value))}>
        {nativeMm === 2.54 && <option value="2.54">KiCad VRML · 2.54 mm</option>}
        <option value="1">Millimetres</option><option value="25.4">Inches</option><option value="0.0254">Mils</option>
        <option value="1000">Metres</option>
      </select>
    </label> : <p className="fe-native-units">Source units from file</p>}
    {nativeMm && <p>Source units are saved in Scale. Reopening shows the default unit and the converted scale.</p>}
    <div className="fe-wide">
      <h4>Offset ({c.unit}) · Z above pads</h4>
      <div className="fe-row">{["X","Y","Z"].map((axis,i) => {
        const key = [legacy ? "at" : "offset", "xyz", i+1];
        const raw = find(record,key)?.value ?? "0";
        const factor = legacy ? 25.4 : 1;
        const value = raw && Number.isFinite(Number(raw)) ? distance(Number(raw)*factor,c.unit) : "";
        return <label key={axis}>offset {axis}
          <input type="number" step="any" value={value} onChange={event => {
            const n = event.currentTarget.valueAsNumber;
            change(put(text,key,Number.isFinite(n) ? String(Number((n*units[c.unit]/factor).toPrecision(15))) : '""'));
          }}/>
        </label>;
      })}</div>
    </div>
  </>;
}
