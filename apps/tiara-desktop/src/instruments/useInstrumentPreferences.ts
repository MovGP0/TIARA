import { useEffect, useMemo, useState } from "react";
import { instrumentPreferences } from "../bridge";
import { useUnit } from "./DeviceContext";
import type { Controls, Device, PreferenceAction, PreferenceRecord } from "./preferenceTypes";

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

// A panel reopened during a save must wait for that write, even across unmounts.
// Other device types and slots continue independently.
const pending = new Map<string, Promise<void>>();

function enqueue(id: string, operation: () => Promise<void>)
{
  const next = (pending.get(id) ?? Promise.resolve()).then(operation);
  pending.set(id, next);
  void next.finally(() => { if (pending.get(id) === next) { pending.delete(id); } });
}

export function useInstrumentPreferences<D extends Device>(device: D, panelSlot: number): View<D>
{
  const slot = useUnit()?.runtime.slot ?? panelSlot;
  const [attempt, retry] = useState(0);
  const binding = useMemo(() => ({ device, slot }), [device, slot, attempt]);
  const [current, setCurrent] = useState<{ binding: typeof binding; view: View<D> }>();

  useEffect(() =>
  {
    const id = device + "/" + slot;
    let active = true;
    let failed = false;
    let waiting = 0;
    let record: PreferenceRecord<D> | undefined;
    const publish = (view: View<D>) => { if (active) { setCurrent({ binding, view }); } };
    const show = () =>
    {
      if (!record || failed) { return; }
      publish({ state: waiting ? "saving" : "ready", revision: record.revision, settings: record.profile.settings,
        save: change => submit(change), reset: () => submit(null) });
    };

    function submit(edit?: Change<D> | null)
    {
      if (!active || failed) { return; }
      waiting++;
      show();
      enqueue(id, async () =>
      {
        if (failed || (!active && edit === undefined)) { return; }
        try
        {
          let action: PreferenceAction<D> = { type: "read", key: binding };
          if (edit !== undefined && record)
          {
            const { revision } = record;
            action = edit === null ? { type: "reset", key: binding, revision } :
              { type: "save", key: binding, revision, profile: { device, settings: edit(record.profile.settings) } };
          }
          const result = await instrumentPreferences<D>(action);
          if (result.version !== 1 || result.slot !== slot || result.profile.device !== device)
          {
            throw new Error("Unexpected instrument settings. Reload and retry.");
          }
          record = result;
          waiting--;
          show();
        }
        catch (error)
        {
          failed = true;
          publish({ state: "error", message: error instanceof Error ? error.message : String(error),
            reload: () => retry(value => value + 1) });
        }
      });
    }
    submit();
    return () => { active = false; };
  }, [binding, device, slot]);

  return current?.binding === binding ? current.view : { state: "loading" };
}
