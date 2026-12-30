export interface Channel { net: number; name: string }
export interface Sequence { enabled: boolean; text: string }
export interface MonitorInfo {
  session: string;
  inputs: Channel[];
  outputs: Channel[];
  issue: string | null;
  sequenceIssue?: string | null;
  sequence: Sequence;
}

export interface Config {
  tx: number;
  rx: number;
  baud: number;
  dataBits: number;
  stopBits: number;
  parity: "none" | "even" | "odd";
}

export type Action =
  | { type: "connect"; config: Config }
  | { type: "disconnect" }
  | { type: "send"; text: string; cr: boolean; lf: boolean }
  | { type: "poll" }
  | { type: "advance" }
  | { type: "sequence"; sequence: Sequence };

export interface Reply {
  connected: boolean;
  received: string;
  issue: string | null;
}
