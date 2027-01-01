import { useId } from "react";
import { Rsx } from "../instruments/Rsx";
import type { Item, ManualSpec, Tool, Unit } from "./manualFootprint";
import type { Point } from "./types";

type Props = {
  spec:ManualSpec; selected:number; unit:Unit; tool:Tool; step:number; snap:boolean;
  select:(index:number)=>void; setOrigin:(point:Point)=>void; place:(item:Item,index?:number)=>void;
};
type Message =
  | { type:"OriginEvent"; point:Point }
  | { type:"SelectEvent"; index:number }
  | { type:"PlaceEvent"; item:Item; index?:number };

export function ManualCanvas({place,select,setOrigin,...snapshot}:Props)
{
  const grid = useId();
  function send(message:Message)
  {
    switch (message.type)
    {
      case "OriginEvent": setOrigin(message.point); break;
      case "SelectEvent": select(message.index); break;
      case "PlaceEvent": place(message.item,message.index); break;
    }
  }
  return <Rsx view="ManualCanvas" snapshot={{...snapshot,grid}} send={send} />;
}
