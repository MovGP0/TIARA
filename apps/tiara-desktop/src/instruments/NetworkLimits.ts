type Axis = "magnitude" | "phase" | "unwrapped" | "delay" | "swr";
type Segment<T> = {
  axis: Axis; kind: "upper" | "lower" | "off"; startHz: T; stopHz: T; start: T; stop: T;
};
export interface Limits { enabled: boolean; visible: boolean; segments: Segment<number>[] }
export interface LimitStatus {
  config: Limits;
  status: "off" | "pending" | "pass" | "fail";
  checked: number;
  violations: { axis: Axis; index: number }[];
}
