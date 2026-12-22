export interface InteractiveOptionsFields
{
  simulationTimeUnitText: string;
  animationTimeUnitText: string;
  singleShotEndTimeText: string;
  soundEnabled: boolean;
  transientModeIndex: number | null;
}

export interface InteractiveOptionsInfo
{
  session: string;
  fields: InteractiveOptionsFields;
  transientModes: string[];
  helpAvailable: boolean;
  helpContext: number;
  error: string | null;
}

export type InteractiveOptionsAction = { type: "open" } |
  { type: "accept"; session: string; fields: InteractiveOptionsFields } |
  { type: "cancel"; session: string };
export interface InteractiveOptionsReply { info: InteractiveOptionsInfo | null }
