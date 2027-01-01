import { Rsx } from "../instruments/Rsx";
import type { Item, Unit } from "./manualFootprint";
import type { Point } from "./types";

type Props = {
  unit:Unit; origin:Point; setOrigin:(p:Point)=>void; item?:Item;
  update:(item:Item)=>void; remove:()=>void; copy:()=>void;
};
type Message =
  | { type:"OriginEvent"; point:Point }
  | { type:"UpdateEvent"; item:Item }
  | { type:"CopyCommand" | "RemoveCommand" };

export function ManualProperties({unit,origin,setOrigin,item,update,remove,copy}:Props)
{
  function send(message:Message)
  {
    switch (message.type)
    {
      case "OriginEvent": setOrigin(message.point); break;
      case "UpdateEvent": update(message.item); break;
      case "CopyCommand": copy(); break;
      case "RemoveCommand": remove(); break;
    }
  }
  return <Rsx view="ManualProperties" snapshot={{unit,origin,item}} send={send} />;
}
