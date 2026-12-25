import type { ScopeSettings } from "./scopeTypes";

export function NumberField({ label, value, set, min, max, integer = false }: {
  label: string; value: number; set: (value: number) => void; min?: number; max?: number; integer?: boolean;
})
{
  return <label>{label}<input aria-label={label} type="number" step={integer ? 1 : "any"} key={value} defaultValue={value}
    min={min} max={max} onKeyDown={e => {
      if (e.key === "Escape") { e.currentTarget.value = String(value); }
      if (e.key === "Enter") { e.currentTarget.blur(); }
    }}
    onBlur={({ currentTarget: field }) => {
      const n = field.valueAsNumber;
      field.value = String(value);
      if (Number.isFinite(n) && (!integer || Number.isInteger(n)) && n >= (min ?? -Infinity) && n <= (max ?? Infinity) && value !== n) { set(n); }
    }} /></label>;
}

export function Choice<T extends string>({ label, value, options, set }: {
  label: string; value: T; options: readonly T[]; set: (value: T) => void;
})
{
  return <label>{label}<select aria-label={label} value={value} onChange={e => set(e.target.value as T)}>
    {options.map(key => <option key={key} value={key}>{key === "ntsc" ? "NTSC" : key === "pal" ? "PAL/SECAM" :
      key === "i2c" ? "I²C" : key === "uart" ? "RS232 / UART" :
      ["spi","can","dc","ac","tx","rx"].includes(key) ? key.toUpperCase() :
      /^[pi]\d/.test(key) ? key.slice(1) + key[0] :
      key[0].toUpperCase()+key.slice(1).replace(/[A-Z]/g, c => " " + c.toLowerCase())}</option>)}
  </select></label>;
}

export function Channel({ label, settings, value, set, optional }: {
  label: string; settings: ScopeSettings; value: number; set: (channel: number) => void; optional?: string;
})
{
  return <label>{label}<select aria-label={label} value={value} onChange={e => set(Number(e.target.value))}>
    {optional && <option value={-1}>{optional}</option>}
    {settings.channels.map((c, i) => <option key={i} value={i}>CH{i + 1}{c.label && " · " + c.label}</option>)}
  </select></label>;
}
