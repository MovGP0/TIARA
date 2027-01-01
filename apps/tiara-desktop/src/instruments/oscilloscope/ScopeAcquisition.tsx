import { Rsx } from "../Rsx";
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
  return <Rsx view="ScopeAcquisition" send={send} snapshot={{
    settings, selected, connected: !!scope, depth, averaged: capture?.averaged ?? 0,
    sourceStepSeconds: capture?.sourceStepSeconds,
    stepSeconds: capture?.stepSeconds,
    frames: frames && {
      recording: frames.recording, segmented: frames.segmented, selected: frames.selected,
      reason: frames.reason, capacity: frames.capacity, limit: frames.limit, count: frames.times.length,
      time: frames.selected === null ? undefined : frames.times[frames.selected],
      previews: frames.recording ? [] : frames.previews.map(row => row[selected]),
    },
  }} />;
}
