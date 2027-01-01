import { useMemo, useState } from "react";
import { Rsx } from "../Rsx";
import { downloadCsv } from "../csv";
import type { LogicCapture } from "../digitalTypes";
import { parallelEvents, type ParallelConfig } from "../parallelDecode";

type Action =
  | { type: "ConfigureCommand"; patch: Partial<ParallelConfig> }
  | { type: "OpenCommand"; open: boolean }
  | { type: "WidthCommand"; width: number }
  | { type: "AssignCommand"; index: number; lane: number }
  | { type: "PageCommand"; offset: number }
  | { type: "LocateCommand"; at: number }
  | { type: "ExportCommand" };

const lanes = Array.from({ length: 16 }, (_, i) => i);

export function ParallelDecoder({ capture, locate }: { capture?: LogicCapture | null; locate: (div: number) => void }) {
  const [config, configure] = useState<ParallelConfig>({
    lanes: [0, 1], clock: null, falling: false, inverted: false, msbFirst: false, radix: 16,
  });
  const [offset, setOffset] = useState(0);
  const [open, expand] = useState(false);
  const events = useMemo(() => open && capture ? parallelEvents(capture, config) : [], [capture, config, open]);
  const start = offset < events.length ? offset : 0;
  function edit(patch: Partial<ParallelConfig>) {
    configure({ ...config, ...patch });
    setOffset(0);
  }
  function dispatch(action: Action) {
    switch (action.type) {
      case "OpenCommand": return expand(action.open);
      case "ConfigureCommand": return edit(action.patch);
      case "WidthCommand":
        return edit({ lanes: [...config.lanes, ...lanes.filter(i => !config.lanes.includes(i))].slice(0, action.width) });
      case "AssignCommand": {
        const next = [...config.lanes];
        const other = next.indexOf(action.lane);
        if (other !== -1) { next[other] = next[action.index]; }
        next[action.index] = action.lane;
        return edit({ lanes: next });
      }
      case "PageCommand": return setOffset(action.offset);
      case "LocateCommand":
        if (capture) { locate((action.at - capture.startPs) * 10 / (capture.endPs - capture.startPs) - 5); }
        return;
      case "ExportCommand": return downloadCsv("parallel.csv", "time_ps,bits,value_base_" + config.radix,
        events.map(e => [e.atPs, e.bits, e.value]));
    }
  }
  const missing = capture && [...config.lanes, ...(config.clock === null ? [] : [config.clock])]
    .filter(i => !capture.channels[i].length).map(i => "D" + i).join(", ");
  return <Rsx view="ParallelDecoder" send={dispatch} snapshot={{
    config, missing, start, count: events.length, events: events.slice(start, start + 32),
  }} />;
}
