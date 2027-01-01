import type { Delay, TimerProgram } from "../powerTypes";

export type ScheduleCommand =
  | { type: "ApplyDelayCommand"; delay: Delay }
  | { type: "ApplyTimerCommand"; program: TimerProgram }
  | { type: "ToggleCommand"; channel: number; enabled: boolean };
