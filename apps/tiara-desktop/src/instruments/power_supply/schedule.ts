export type ScheduleCommand =
  | { type: "ResizeCommand" | "CyclesCommand" | "ConditionCommand" | "ThresholdCommand"; value: string }
  | { type: "EndCommand"; value: "last" | "on" | "off" }
  | { type: "ContinuousCommand" | "AlternateCommand"; enabled: boolean }
  | { type: "PageCommand"; offset: number }
  | { type: "EditGroupCommand"; index: number; field: "volts" | "currentLimit" | "seconds" | "enabled"; value: string }
  | { type: "ApplyCommand" | "ToggleCommand" };
export const pageSize = 6;
