import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import type { Scope, ScopeControl, ScopeSettings } from "../scopeTypes";
import "../scopeAcquisition.css";

interface Props {
  settings: ScopeSettings;
  scope?: Scope;
  selected: number;
  send: (command: ScopeControl) => void;
}

export function ScopeAcquisition({ settings, scope, selected, send }: Props) {
  const capture = scope?.capture;
  const depth = capture?.channels.find(t => t != null)?.volts.length ?? 0;
  const frames = scope?.frames;
  const step = capture?.stepSeconds;
  return <Rsx view="ScopeAcquisition" send={send} snapshot={{
    settings, selected, connected: !!scope, depth, averaged: capture?.averaged ?? 0,
    sourceStepSeconds: capture?.sourceStepSeconds,
    sample: step && { rate: readingText(1 / step, "Sa/s"), period: readingText(step, "s"), span: readingText((depth - 1) * step, "s") },
    frames: frames && {
      recording: frames.recording, segmented: frames.segmented, selected: frames.selected,
      reason: frames.reason, capacity: frames.capacity, limit: frames.limit, count: frames.times.length,
      time: frames.selected === null ? undefined : readingText(frames.times[frames.selected], "s"),
      previews: frames.recording ? [] : frames.previews.map(row => row[selected]),
    },
  }} />;
}
