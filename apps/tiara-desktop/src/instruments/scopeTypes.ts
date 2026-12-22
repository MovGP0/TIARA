/** Device-owned settings and samples use SI units. CH1 is source index 0. */
export interface Vertical
{
  enabled: boolean;
  voltsPerDiv: number;
  offsetVolts: number;
}

export interface ScopeSettings
{
  channels: Vertical[];
  secondsPerDiv: number;
  positionDiv: number;
  trigger: { source: number; slope: "rising" | "falling"; levelVolts: number; auto: boolean };
  cursors: { enabled: boolean; source: number; timeDiv: number[]; voltageDiv: number[] };
}

export interface Trace
{
  volts: number[];
  measurements: {
    minVolts: number; maxVolts: number; peakToPeakVolts: number;
    meanVolts: number; rmsVolts: number; frequencyHz: number | null;
  };
}

export interface Capture
{
  startSeconds: number;
  stepSeconds: number;
  triggerSeconds: number | null;
  channels: (Trace | null)[];
}

export interface Scope
{
  mode: "run" | "single" | "stop";
  settings: ScopeSettings;
  capture: Capture | null;
  stored: Capture | null;
}

export type ScopeControl = Scope["mode"] | "autoSetup" | "store" | "clearStorage" | "reset" | { settings: ScopeSettings };

export function scopeInputs(settings: ScopeSettings, channels: readonly { number: number }[])
{
  const active = (index: number) => settings.channels[index].enabled && channels.some(c => c.number === index + 1);
  return { connected: settings.channels.some((_, i) => active(i)), triggered: active(settings.trigger.source) };
}
