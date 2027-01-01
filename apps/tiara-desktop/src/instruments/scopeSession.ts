import { releaseScopeHistory } from "../wasm.ts";
import { useRef } from "react";
import { useDeviceBank, useUnit } from "./DeviceContext";
import { initialView, type ScopeView } from "./scopeView";

export interface ScopeSession { view: ScopeView; id: number; generation: number }

// A placed instrument is owned by its schematic runtime. The floating
// instrument has one slot per open document. Closed sheets can be collected.
const sessions = new WeakMap<object, ScopeSession>();

let nextSession = 0;
const histories = new FinalizationRegistry<number>(releaseScopeHistory);

export function useScopeSession()
{
  const fallback = useRef({});
  const bank = useDeviceBank();
  const owner = useUnit()?.runtime ?? bank ?? fallback.current;
  let session = sessions.get(owner);
  if (!session)
  {
    session = { view: initialView(), id: ++nextSession, generation: 0 };
    histories.register(owner, session.id);
    sessions.set(owner, session);
  }
  return session;
}
