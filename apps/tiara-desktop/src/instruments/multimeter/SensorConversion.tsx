import { Rsx } from "../Rsx";
import { useState } from "react";
import { useUnit } from "../DeviceContext";
import { unit, type References } from "../meterMath";
import { curveError, newCurve, SensorLibrary, sensorValue, type SensorCurve } from "./sensorCurve";
import type { BenchMeter } from "../types";

function saved(library: SensorLibrary)
{
  try { return { list: library.load(), error: "" }; }
  catch { return { list: [], error: "Cannot read this meter’s saved sensors." }; }
}

export function SensorConversion({ refs, change, reading, slot }: {
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; slot: number;
})
{
  const owner = useUnit()?.runtime.slot ?? slot;
  const [library] = useState(() => new SensorLibrary(owner, refs.mode));
  const [catalog, setCatalog] = useState(() => saved(library));
  const active = catalog.list.find(item => item.name === refs.sensor);
  const [draft, setDraft] = useState<SensorCurve>(() => active ?? newCurve());
  const [edit, setEdit] = useState(!active);
  const [failure, setFailure] = useState("");
  const message = curveError(draft);
  const input = reading?.type === "value" && reading.unit === unit(refs.mode) ? reading.value : undefined;
  const result = input === undefined || message ? undefined : sensorValue(draft, input);

  function recall(name: string)
  {
    const item = catalog.list.find(curve => curve.name === name);
    setDraft(item ?? newCurve());
    change({ ...refs, sensor: name });
    setFailure("");
    setEdit(!item);
  }

  function save()
  {
    try
    {
      setCatalog({ list: library.save(draft, refs.sensor), error: "" });
      change({ ...refs, sensor: draft.name.trim() });
      setFailure("");
      setEdit(false);
    }
    catch (error) { setFailure(error instanceof Error ? error.message : "Unable to save this sensor."); }
  }

  function update(index: number, column: "input" | "quantity", value: string)
  {
    setDraft({ ...draft, pairs: draft.pairs.map((pair, i) => i === index ? { ...pair, [column]: value } : pair) });
  }

  type SensorCommand = { type: "RecallCommand"; name: string } | { type: "NameCommand" | "UnitCommand"; value: string }
    | { type: "PairCommand"; index: number; column: "input" | "quantity"; value: string }
    | { type: "RemoveCommand"; index: number } | { type: "AddCommand" | "SaveCommand" | "CancelCommand" | "EditCommand" };
  function send(command: SensorCommand)
  {
    switch (command.type)
    {
      case "RecallCommand": recall(command.name); break;
      case "NameCommand": setDraft({ ...draft, name: command.value }); break;
      case "UnitCommand": setDraft({ ...draft, unit: command.value }); break;
      case "PairCommand": update(command.index, command.column, command.value); break;
      case "RemoveCommand": setDraft({ ...draft, pairs: draft.pairs.filter((_, n) => n !== command.index) }); break;
      case "AddCommand": setDraft({ ...draft, pairs: [...draft.pairs, { input: "", quantity: "" }] }); break;
      case "SaveCommand": save(); break;
      case "CancelCommand": recall(refs.sensor); break;
      case "EditCommand": setEdit(true); break;
    }
  }
  return <Rsx view="SensorConversion" snapshot={{
    reading: input === undefined || message ? "—" : result === undefined
      ? "Outside curve" : Number(result.toPrecision(6)) + " " + draft.unit.trim(),
    selected: refs.sensor, names: catalog.list.map(curve => curve.name), edit, draft, unit: unit(refs.mode),
    active: !!active, invalid: !!message || !!catalog.error, error: catalog.error || failure || (edit && message) || "",
  }} send={send} />;
}
