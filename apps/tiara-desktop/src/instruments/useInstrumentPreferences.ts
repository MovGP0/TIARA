import { useEffect, useMemo, useState } from "react";
import { instrumentPreferences } from "../bridge";
import { PreferenceSession } from "../wasm.ts";
import { useUnit } from "./DeviceContext";
import type { Controls, Device } from "./preferenceTypes";

type Change<D extends Device> = (previous: Controls[D]) => Controls[D];
type View<D extends Device> =
  | { state: "loading" }
  | { state: "error"; message: string; reload: () => void }
  | {
    state: "ready" | "saving";
    revision: number;
    settings: Controls[D];
    save: (change: Change<D>) => void;
    reset: () => void;
  };

type PreferenceResponse<D extends Device> =
  | { state: "error"; error: unknown }
  | { state: "ready" | "saving"; revision: number; settings: Controls[D] };

export function useInstrumentPreferences<D extends Device>(device: D, panelSlot: number): View<D>
{
  const slot = useUnit()?.runtime.slot ?? panelSlot;
  const [attempt, retry] = useState(0);
  const binding = useMemo(() => ({ device, slot }), [device, slot, attempt]);
  const [current, setCurrent] = useState<{ binding: typeof binding; view: View<D> }>();

  useEffect(() =>
  {
    const session = new PreferenceSession(device, slot, instrumentPreferences, (response: PreferenceResponse<D>) =>
    {
      const view: View<D> = response.state === "error" ? {
        state: "error",
        message: response.error instanceof Error ? response.error.message : String(response.error),
        reload: () => retry(value => value + 1),
      } : {
        ...response,
        save: change => session.save(change),
        reset: () => session.reset(),
      };
      setCurrent({ binding, view });
    });
    return () => session.close();
  }, [binding, device, slot]);

  return current?.binding === binding ? current.view : { state: "loading" };
}
