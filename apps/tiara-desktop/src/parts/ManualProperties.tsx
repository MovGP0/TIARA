import { factor, mm, show, tools, type Item, type ManualPad, type Unit } from "./manualFootprint";
import type { Point } from "./types";

type Props = {
  unit:Unit; origin:Point; setOrigin:(p:Point)=>void; item?:Item;
  update:(item:Item)=>void; remove:()=>void; copy:()=>void;
};
const layers = ["F.SilkS","B.SilkS","F.Fab","B.Fab","F.CrtYd","B.CrtYd"];

export function ManualProperties({unit,origin,setOrigin,item,update,remove,copy}:Props)
{
  const number = (label:string,value:number,set:(n:number)=>void,rotation=false) =>
    <label key={label}>{label}<input type="number" step="any"
      value={show(value,rotation ? "mm" : unit)} onChange={event => {
        const input = event.currentTarget.valueAsNumber;
        set(mm(rotation ? input : input*factor(unit)));
      }}/></label>;

  function pair(label:string,p:Point,set:(p:Point)=>void,axes=["X","Y"])
  {
    return axes.map((axis,i) => number(label+" "+axis,p[i],value =>
    {
      const next:Point = [...p];
      next[i] = value;
      set(next);
    }));
  }

  function padFields(pad:ManualPad)
  {
    const patch = (change:Partial<ManualPad>) => update({...pad,...change});
    const dimensions = (label:string,value:Point,set:(p:Point)=>void) => pad.shape==="circle"
      ? number(label+" diameter",value[0],n=>set([n,n]))
      : pair(label,value,set,["width","height"]);
    return <>
      <label>Pad number<input maxLength={64} value={pad.number} onChange={e=>patch({number:e.target.value})}/></label>
      <label>Mount<select aria-label="Mount" value={pad.mount} onChange={e=>{
        const mount = e.target.value as ManualPad["mount"];
        if (mount==="throughHole")
        {
          const d = mm(Math.min(...pad.size)/2);
          patch({mount,paste:false,drill:[d,d]});
        }
        else { patch({mount,paste:pad.drill ? true:pad.paste,drill:undefined,innerSize:undefined}); }
      }}>
        <option value="throughHole">Through-hole</option>
        <option value="front">Front SMD</option>
        <option value="back">Back SMD</option>
      </select></label>
      <label>Pad shape<select aria-label="Pad shape" value={pad.shape} onChange={e=>{
        const shape = e.target.value as ManualPad["shape"];
        const size = (p:Point):Point => shape==="circle" ? [p[0],p[0]]:p;
        patch({shape,size:size(pad.size),innerSize:pad.innerSize && size(pad.innerSize)});
      }}>
        <option value="circle">Circle</option><option value="rect">Rectangle</option>
        <option value="roundrect">Round rectangle</option><option value="oval">Oval</option>
      </select></label>
      {number("Rotation (°)",pad.rotation,n=>patch({rotation:n}),true)}
      {pair("Position",pad.at,at=>patch({at}))}
      <h4>Copper · {pad.drill ? "both sides" : pad.mount==="front" ? "front":"back"}</h4>
      {pad.drill && <label className="mf-check mf-wide"><input type="checkbox" checked={!!pad.innerSize}
        onChange={e=>patch({innerSize:e.target.checked ? [...pad.size] : undefined})} />Different inner copper</label>}
      {dimensions("Pad",pad.size,size=>patch({size}))}
      {pad.drill && <>
        {pad.innerSize && dimensions("Inner",pad.innerSize,innerSize=>patch({innerSize}))}
        <h4>Drill</h4>
        {pair("Drill",pad.drill,drill=>patch({drill}),["width","height"])}
        <p>Use equal dimensions for a round hole or different dimensions for a slot.</p>
      </>}
      <label className="mf-check"><input type="checkbox" checked={pad.mask}
        onChange={e=>patch({mask:e.target.checked})}/>Solder mask</label>
      {!pad.drill && <label className="mf-check"><input type="checkbox" checked={pad.paste}
        onChange={e=>patch({paste:e.target.checked})}/>Solder paste</label>}
    </>;
  }
  return <section className="mf-properties" aria-label="Item properties">
    <h3>{item ? tools[item.kind] : "Origin"} · {unit}</h3>
    <div className="mf-fields">
      {!item ? <>
        {pair("Origin",origin,setOrigin)}
        <button type="button" className="mf-wide" onClick={()=>setOrigin([0,0])}>Reset origin</button>
        <p>Place the crosshair at the intended mounting point. Saving subtracts this origin from each position.</p>
      </> : item.kind==="pad" ? padFields(item) : <>
        {item.kind==="text" ? <>
          <label className="mf-wide">Text content<input maxLength={256} value={item.text}
            onChange={e=>update({...item,text:e.target.value})}/></label>
          {pair("Position",item.at,at=>update({...item,at}))}
          {number("Text size",item.size,size=>update({...item,size}))}
          {number("Rotation (°)",item.rotation,rotation=>update({...item,rotation}),true)}
        </> : <>
          {item.kind==="circle" ? pair("Center",item.center,center=>update({...item,center}))
            : pair("Start",item.start,start=>update({...item,start}))}
          {item.kind==="arc" && pair("Mid",item.mid,mid=>update({...item,mid}))}
          {pair("End",item.end,end=>update({...item,end}))}
        </>}
        {number("Stroke width",item.width,width=>update({...item,width}))}
        <h4>Layers</h4>
        {layers.map(layer => <label key={layer} className="mf-check">
          <input type="checkbox" checked={item.layers.includes(layer)}
            onChange={e=>update({...item,layers:e.target.checked ? [...item.layers,layer] : item.layers.filter(l=>l!==layer)})}/>
          {layer}
        </label>)}
      </>}
    </div>
    {item && <div className="mf-actions">
      <button type="button" onClick={copy}>Duplicate</button>
      <button type="button" onClick={remove}>Remove</button>
    </div>}
  </section>;
}
