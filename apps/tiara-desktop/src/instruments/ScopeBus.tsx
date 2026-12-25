import { useState } from "react";
import { Channel, Choice, NumberField } from "./ScopeTriggerFields";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { Scope, ScopeSettings } from "./scopeTypes";
import { newBus, type Input, type Bus, type Decoded, type BusMatch } from "./scopeTrigger.ts";

function describe(e: Decoded, base: number)
{
  const show = (n: number) => n.toString(base).toUpperCase();
  const data = e.bytes.length ? e.bytes.map(show).join(" ") : e.value == null ? "" : show(e.value);
  const ack = e.ack == null ? "" : e.ack ? "ACK" : "NACK";
  return [e.kind, e.id == null ? "" : (e.extended ? "Ext " : "ID ") + show(e.id), data, ack, e.error].filter(Boolean).join(" ");
}

export function ScopeDecodeOverlay({ scope, x }: { scope: Scope; x: (sampleIndex: number) => number })
{
  const c = scope.capture;
  if (!c?.decoded?.length) { return null; }
  const pos = (t: number) => x((t - c.startSeconds) / c.stepSeconds);
  let right = -Infinity;
  return <g aria-label="Decoded words" fontSize="18">
    {c.decoded.map((event,i) => {
      const left = pos(event.startSeconds);
      const width = Math.max(2,pos(event.endSeconds) - left);
      const color = event.error ? "#ff947d" : "#b1e4ff";
      const text = describe(event,16);
      const label = left > right;
      if (label) { right = left + text.length*11 + 12; }
      return <g key={i}>
        <title>{text}</title>
        <rect x={left} y="744" height="24" width={width} stroke={color} fill="#152733" opacity="0.88"/>
        {label && <text x={left + 4} y="763" fill={color}>{text}</text>}
      </g>;
    })}
  </g>;
}

function save(events: Decoded[])
{
  const rows = events.map(e => [e.startSeconds,e.endSeconds,e.kind,e.id,e.extended,e.value,e.bytes.join(" "),e.ack,e.error].join(","));
  const file = new Blob([["start_s,end_s,event,id,extended,value,bytes,ack,error", ...rows].join("\r\n")],{type:"text/csv;charset=utf-8"});
  const link = document.createElement("a");
  link.download = "scope-bus.csv";
  link.href = URL.createObjectURL(file);
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href),30000);
}

function EventTable({ events }: { events: Decoded[] })
{
  const [offset,setOffset] = useState(0);
  const [radix,setRadix] = useState("hex");
  const base = radix === "hex" ? 16 : radix === "binary" ? 2 : 10;
  const n = Math.min(offset,Math.max(0,events.length-1));
  if (!events.length) { return <small>No decoded events in this acquisition.</small>; }
  return <>
    <div className="scope-bank">
      <Choice label="Radix" value={radix} options={["hex","decimal","binary"]} set={setRadix} />
      <NumberField label={"Event of "+events.length} min={1} max={events.length} integer value={n+1} set={i => setOffset(i-1)} />
    </div>
    <div className="scope-row">
      <PanelKey disabled={!n} onPress={() => setOffset(Math.max(0,n-8))}>Previous</PanelKey>
      <PanelKey disabled={n+8>=events.length} onPress={() => setOffset(n+8)}>Next</PanelKey>
      <PanelKey onPress={() => save(events)}>Export events</PanelKey>
    </div>
    <table aria-label="Decoded events" style={{ fontSize:"12px", textAlign:"left", overflowWrap:"anywhere" }}>
      <thead><tr><th>Start</th><th>End</th><th>Event</th></tr></thead>
      <tbody>{events.slice(n,n+8).map((e,i) => <tr key={i}>
        <td>{readingText(e.startSeconds,"s")}</td><td>{readingText(e.endSeconds,"s")}</td><td>{describe(e,base)}</td>
      </tr>)}</tbody>
    </table>
  </>;
}

const conditions = {
  parallel: ["observe","data"],
  uart: ["observe","start","frame","parity","data"],
  i2c: ["observe","start","repeat","stop","missingAck","address","data"],
  spi: ["observe","data"],
  can: ["observe","start","stop","identifier","data","combined","overload","stuff"],
};

function matcher(event: string, width: number): BusMatch
{
  return { event, ...(event === "address" && { address:0 }),
    ...(event === "identifier" && { remote:false }),
    ...(["identifier","combined"].includes(event) && { id:0,extended:false }),
    ...(["data","combined"].includes(event) && { value:0,mask:2**width-1 }) };
}

export function ScopeBus({ settings, bus: b, on, set, scope }: {
  settings: ScopeSettings; bus: Bus; on: BusMatch; set: (bus: Bus, on: BusMatch) => void; scope?: Scope;
})
{
  const edit = (bus: Bus) => set(bus,on);
  const match = (fields: Partial<BusMatch>) => set(b, { ...on,...fields });
  const width = "width" in b ? b.width : b.protocol === "parallel" ? 4 : b.protocol === "can" ? 32 : 8;

  function input(label: string, value: Input | null, change: (value: Input | null) => void, optional?: string)
  {
    return <div key={label} className="scope-bank">
      <Channel label={label} settings={settings} value={value?.channel ?? -1} optional={optional}
        set={channel => change(channel === -1 ? null : { channel, threshold:value?.threshold ?? 1.65 })} />
      {value && <NumberField label={label+" ("+(settings.channels[value.channel].unit ?? "V")+")"} value={value.threshold}
        set={threshold => change({ ...value,threshold })} />}
    </div>;
  }

  return <>
    <div className="scope-bank">
      <Choice label="Protocol" value={b.protocol} options={["parallel","uart","i2c","spi","can"]}
        set={protocol => set(newBus(protocol), { event:"observe" })} />
      <Choice label="Bus trigger" value={on.event} options={conditions[b.protocol]}
        set={event => set(b,matcher(event,width))} />
    </div>
    {on.event === "observe" && <small>Observe decodes the captured waveform using the analog edge trigger.</small>}
    {b.protocol === "parallel" && b.bits.map((bit,i) =>
      input("Bit "+i,bit,value => edit({ ...b,bits:b.bits.map((v,j) => i===j ? value : v) }),"Unused"))}
    {b.protocol === "parallel" && input("Bus clock",b.clock,clock => edit({ ...b,clock }),"Unclocked")}
    {b.protocol === "uart" && <>
      <div className="scope-bank">
        <Choice label="Direction" value={b.tx ? "tx" : "rx"} options={["rx","tx"]} set={v => edit({ ...b,tx:v==="tx" })} />
        <Choice label="Polarity" value={b.inverted ? "inverted" : "normal"} options={["normal","inverted"]}
          set={v => edit({ ...b,inverted:v==="inverted" })} />
        <Choice label="Parity" value={b.parity} options={["none","odd","even"]} set={parity => edit({ ...b,parity })} />
        <Choice label="Stop bits" value={String(b.stop)} options={["1","1.5","2"]} set={v => edit({ ...b,stop:Number(v) })} />
      </div>
    </>}
    {"input" in b && <>
      {input("Serial input",b.input,input => input && edit({ ...b,input }))}
      <NumberField label="Baud (bit/s)" min={1} integer value={b.baud} set={baud => edit({ ...b,baud })} />
      <small>Set the timebase for at least 4 samples per bit.</small>
    </>}
    {b.protocol === "can" && <div className="scope-bank">
      <Choice label="CAN signal" value={b.signal} options={["high","low","transceiver","differential"]} set={signal => edit({ ...b,signal })} />
      <NumberField label="Sample point (%)" min={5} max={95} value={b.position*100} set={v => edit({ ...b,position:v/100 })} />
    </div>}
    {"data" in b && <>
      {input(b.protocol==="spi"?"SCLK":"SCL",b.clock,clock => clock && edit({ ...b,clock }))}
      {input(b.protocol==="spi"?"SPI data":"SDA",b.data,data => data && edit({ ...b,data }))}
    </>}
    {b.protocol === "spi" && <>
      {input("Chip select",b.select,select => edit({ ...b,select }),"Idle timeout")}
      {b.select ? <Choice label="CS active" options={["low","high"]} value={b.activeLow?"low":"high"}
        set={v => edit({ ...b,activeLow:v==="low" })} /> :
        <NumberField label="Clock idle (s)" value={b.idle} min={1e-12} max={10} set={idle => edit({ ...b,idle })} />}
    </>}
    {"edge" in b && b.clock && <Choice label="Sample edge" value={b.edge}
      options={["rising","falling"]} set={edge => edit({ ...b,edge })} />}
    {"width" in b && <div className="scope-bank">
      <NumberField label="Data bits" min={b.protocol==="spi"?1:5} max={b.protocol==="spi"?32:9} integer value={b.width}
        set={width => set({ ...b,width },matcher(on.event,width))} />
      <Choice label="First bit" options={["msb","lsb"]} value={b.lsb?"lsb":"msb"} set={v => edit({ ...b,lsb:v==="lsb" })} />
    </div>}
    {on.address != null && <NumberField label="Address (decimal)" integer min={0} max={127} value={on.address} set={address => match({address})} />}
    {on.id != null && <>
      <NumberField label="Identifier (decimal)" integer min={0} max={on.extended ? 0x1fffffff : 0x7ff} value={on.id} set={id => match({id})} />
      <label><input type="checkbox" checked={on.extended} onChange={e => match({extended:e.target.checked,id:0})} /> Extended ID</label>
      {on.event==="identifier" && <label><input type="checkbox" checked={on.remote} onChange={e => match({ remote:e.target.checked })}/> Remote frame</label>}
    </>}
    {on.value != null && on.mask != null && <>
      <div className="scope-bank">
        <NumberField label="Word (decimal)" min={0} max={2**width-1} integer value={on.value} set={value => match({value})} />
        <NumberField label="Mask (decimal)" min={0} max={2**width-1} integer value={on.mask} set={mask => match({mask})} />
      </div>
      <small>Zero mask bits ignore the corresponding word bits.{b.protocol==="can" && " The word uses up to the first four bytes, most significant first."}</small>
    </>}
    <EventTable events={scope?.capture?.decoded ?? []} />
  </>;
}
