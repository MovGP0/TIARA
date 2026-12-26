import { useState } from "react";
import type { ReactNode } from "react";
import type { PatternMemory, PatternProtocol, PatternSettings } from "./digitalTypes";

type Kind = PatternProtocol["kind"];
const outputs = Array.from({ length: 16 }, (_, i) => i);
const defaults: Record<Kind, PatternProtocol> = {
  lanes: { kind: "lanes" },
  rs232: { kind: "rs232", tx: 0, dataBits: 8, parity: "none", stopHalves: 2 },
  spi: { kind: "spi", clock: 1, data: 0, cs: 2, cpol: false, cpha: false, csHigh: false, lsbFirst: false, frameBytes: 1 },
  i2c: { kind: "i2c", clock: 1, data: 0, address: null, read: false },
  parallel: { kind: "parallel", clock: 0, phase: 0, msbFirst: false, mask: null, triState: 0 },
};
export const maxima = {
  lanes: { rate: 50e6, count: 262144 }, rs232: { rate: 60e6, count: 35840 },
  spi: { rate: 60e6, count: 40960 }, i2c: { rate: 15e6, count: 10240 }, parallel: { rate: 100e6, count: 131072 },
};

export function NumberField({ label, value, min = 0, max, fraction, change }: {
  label: string; value: number; min?: number; max: number; fraction?: boolean; change: (n: number) => void;
})
{
  const [invalid, setInvalid] = useState(false);
  return <label>{label}<input key={value} type="number" defaultValue={value} min={min} max={max} step={fraction ? "any" : 1}
    aria-invalid={invalid} onKeyDown={e => { if (e.key === "Enter") { e.currentTarget.blur(); } }}
    onBlur={e =>
    {
      const n = e.currentTarget.valueAsNumber;
      const valid = n >= min && n <= max && (fraction || Number.isInteger(n));
      setInvalid(!valid);
      if (!valid) { e.currentTarget.value = String(value); }
      else if (n !== value) { change(n); }
    }} />
    {invalid && <small role="alert">Enter {fraction ? "a value" : "an integer"} from {min} to {max}.</small>}
  </label>;
}

function HexEditor({ memory, change, limit, minimum }: {
  memory: PatternMemory; change: (m: PatternMemory) => void; limit: number; minimum: number;
})
{
  const [word, select] = useState(0);
  const [invalid, warn] = useState(false);
  const start = word - (word % 4);
  return <div className="pattern-memory">
    <div className="logic-pair">
      <NumberField label="Byte offset" value={memory.offset} max={262144 - memory.count} change={offset => change({ ...memory, offset })} />
      <NumberField label="Output bytes" value={memory.count} min={minimum} max={Math.min(limit, 262144 - memory.offset)}
        change={count => change({ ...memory, count })} />
    </div>
    <div className="logic-pair">
      <NumberField label="Word address" value={word} max={131071} change={select} />
      <small>16-bit hex words. Low byte first. Addresses below are byte offsets in hex.</small>
    </div>
    <div className="pattern-words">{[start, start + 1, start + 2, start + 3].map(i =>
    {
      const hex = (memory.words[i] ?? 0).toString(16).padStart(4, "0").toUpperCase();
      const address = (2 * i).toString(16).padStart(5, "0").toUpperCase();
      return <label key={i} data-active={word === i}>{address}<input aria-label={"Data at " + address}
        key={hex} defaultValue={hex} spellCheck={false} onFocus={() => select(i)}
        onKeyDown={e => { if (e.key === "Enter") { e.currentTarget.blur(); } }}
        onBlur={e =>
        {
          const value = e.currentTarget.value.trim();
          const valid = /^[0-9a-f]{1,4}$/i.test(value);
          warn(!valid);
          if (!valid) { e.currentTarget.value = hex; return; }
          const n = parseInt(value, 16);
          e.currentTarget.value = value.toUpperCase().padStart(4, "0");
          if ((memory.words[i] ?? 0) === n) { return; }
          const words = { ...memory.words };
          if (n === 0) { delete words[i]; } else { words[i] = n; }
          change({ ...memory, words });
        }} /></label>;
    })}</div>
    {invalid && <small role="alert">Enter one to four hexadecimal digits per word.</small>}
  </div>;
}

function Line({ name, value, used = [], change }: { name: string; value: number; used?: number[]; change: (n: number) => void })
{
  return <label>{name}<select value={value} onChange={e => change(Number(e.target.value))}>
    {outputs.map(i => <option key={i} value={i} disabled={used.includes(i)}>D{i}</option>)}
  </select></label>;
}

export function PatternProgram({ settings, protocol: p, change, input, selected }: {
  settings: PatternSettings; protocol: PatternProtocol; change: (patch: Partial<PatternSettings>) => void;
  input: (index: number) => ReactNode; selected: number;
})
{
  const memory = settings.memory ?? { words: {}, offset: 0, count: 2 };
  const program = (protocol: PatternProtocol) => change({ protocol });
  return <>
    <label>Output mode<select value={p.kind} onChange={e => program(defaults[e.target.value as Kind])}>
      <option value="lanes">Lane patterns</option><option value="rs232">RS232</option><option value="spi">SPI</option>
      <option value="i2c">I²C</option><option value="parallel">Parallel</option>
    </select></label>
    {p.kind !== "lanes" && <HexEditor memory={memory} change={next => change({ memory: next })}
      minimum={p.kind === "spi" ? p.frameBytes : 1} limit={maxima[p.kind].count} />}
    {p.kind === "rs232" && <>
      <div className="logic-pair">
        <Line name="TX" value={p.tx} change={tx => program({ ...p, tx })} />{input(p.tx)}
        <NumberField label="Data bits" min={5} max={8} value={p.dataBits} change={dataBits => program({ ...p, dataBits })} />
        <label>Check bit<select value={p.parity} onChange={e => program({ ...p, parity: e.target.value as typeof p.parity })}>
          <option value="none">None</option><option value="odd">Odd</option><option value="even">Even</option>
          <option value="fixed0">Fixed 0</option><option value="fixed1">Fixed 1</option></select></label>
        <label>Stop bits<select value={p.stopHalves} onChange={e => program({ ...p, stopHalves: Number(e.target.value) })}>
          {[2,3,4].map(n => <option key={n} value={n}>{n/2}</option>)}</select></label>
      </div>
      <small>Logic TX idles high for one bit before start. Low bits first. Bipolar line voltages are unavailable.</small>
    </>}
    {(p.kind === "spi" || p.kind === "i2c") && <div className="logic-pair">
      <Line name="Clock lane" value={p.clock} used={p.kind === "spi" ? [p.data,p.cs] : [p.data]} change={clock => program({ ...p, clock })} />{input(p.clock)}
      <Line name="Data lane" value={p.data} used={p.kind === "spi" ? [p.clock,p.cs] : [p.clock]} change={data => program({ ...p, data })} />{input(p.data)}
    </div>}
    {p.kind === "spi" && <>
      <div className="logic-pair">
        <Line name="CS lane" value={p.cs} used={[p.clock,p.data]} change={cs => program({ ...p, cs })} />{input(p.cs)}
        <NumberField label="Bytes per frame" value={p.frameBytes} min={1} max={Math.min(3,memory.count)}
          change={frameBytes => program({ ...p, frameBytes })} />
        <label>Bit order<select value={Number(p.lsbFirst)} onChange={e => program({ ...p, lsbFirst: e.target.value === "1" })}>
          <option value="0">MSB first</option><option value="1">LSB first</option></select></label>
        <label><input type="checkbox" checked={p.cpol} onChange={e => program({ ...p, cpol: e.target.checked })} /> CPOL 1</label>
        <label><input type="checkbox" checked={p.cpha} onChange={e => program({ ...p, cpha: e.target.checked })} /> CPHA 1</label>
        <label><input type="checkbox" checked={p.csHigh} onChange={e => program({ ...p, csHigh: e.target.checked })} /> Active-high CS</label>
      </div>
      <small>Incomplete frames are padded with zero bytes.</small>
    </>}
    {p.kind === "i2c" && <>
      <div className="logic-pair">
        <label><input type="checkbox" checked={p.address !== null} onChange={e => program({ ...p, address: e.target.checked ? 0 : null, read: false })} /> Send address</label>
        {p.address !== null && <NumberField label="7-bit address" value={p.address} max={127} change={address => program({ ...p, address })} />}
        <label>Operation<select disabled={p.address === null} value={p.read ? "read" : "write"} onChange={e => program({ ...p, read: e.target.value === "read" })}>
          <option value="write">Write</option><option value="read">Read</option></select></label>
      </div>
      <small>Slave ACK and read slots release SDA to Z. No slave response, clock stretching or bidirectional sampling.</small>
    </>}
    {p.kind === "parallel" && <>
      <div className="logic-pair">
        <label>Clock output<select value={p.clock} onChange={e => program({ ...p, clock: Number(e.target.value) })}>
          <option value="0">C0</option><option value="1">C1</option></select></label>{input(16+p.clock)}
        <label>Phase<select value={p.phase} onChange={e => program({ ...p, phase: Number(e.target.value) })}>
          {[0,90,180,270].map(n => <option key={n} value={n}>{n}°</option>)}</select></label>
        <label>Bit order<select value={Number(p.msbFirst)} onChange={e => program({ ...p, msbFirst: e.target.value === "1" })}>
          <option value="0">D0 = LSB</option><option value="1">D0 = MSB</option></select></label>
        <label>Mask lane<select value={p.mask ?? -1} onChange={e =>
        {
          const mask = Number(e.target.value);
          program({ ...p, mask: mask < 0 ? null : mask, triState: mask < 0 ? 0 : p.triState });
        }}><option value="-1">None</option>{outputs.map(i => <option key={i} value={i}>D{i}</option>)}</select></label>
        <label><input type="checkbox" disabled={p.mask === null} checked={!!(p.triState & (1 << selected))}
          onChange={() => program({ ...p, triState: p.triState ^ (1 << selected) })} /> Tri-state D{selected}</label>
      </div>
      <small>Mask starts at word zero. A 1 releases selected outputs to Z.</small>
    </>}
  </>;
}
