import type { BlockSpec, FlowAction, FlowBlock, FlowTarget } from "./bridge";

export const names: Record<string, string> = {
  start: "Start", stop: "Stop", delay: "Delay", code: "Code", assign: "Assignment",
  testBit: "Bit test", read: "Read port", write: "Write port", interrupt: "Interrupt",
  arithmetic: "Arithmetic", compare: "Comparison", copy: "Copy", add: "Add", writeVariable: "Write variable",
};

export const palette: BlockSpec[] = [
  { kind: "delay", duration: 10, micros: false },
  { kind: "assign", variable: "value", value: 0 },
  { kind: "copy", variable: "result", source: "value" },
  { kind: "add", variable: "result", source: "value" },
  { kind: "testBit", variable: "value", bit: 0 },
  { kind: "read", variable: "value", port: "PORTA", mask: 255 },
  { kind: "write", port: "PORTB", mask: 255, value: 1 },
  { kind: "writeVariable", port: "PORTB", variable: "result", mask: 255 },
  { kind: "code", lines: ["NOP"] },
  { kind: "start" }, { kind: "stop" },
];

export function caption(block: FlowBlock) {
  return block.captions[0] || names[block.kind] || block.kind;
}

export function description(block: FlowBlock) {
  return (block.userLabel || caption(block)) + " · #" + block.id;
}

export function branches(kind: string) {
  return kind === "stop" ? [] : kind === "testBit" || kind === "compare" ? ["Yes", "No"] : ["Next"];
}

// Keep raw text until Apply so an empty number never silently becomes zero.
export function fields(block: FlowBlock) {
  const spec = block.spec;
  return {
    label: block.userLabel,
    port: spec && "port" in spec ? spec.port : "PORTA",
    mask: spec && "mask" in spec ? String(spec.mask) : "",
    variable: spec && "variable" in spec ? spec.variable : "",
    source: spec && "source" in spec ? spec.source : "",
    value: spec && "value" in spec ? String(spec.value) : "",
    duration: spec?.kind === "delay" ? String(spec.duration) : "",
    micros: spec?.kind === "delay" && spec.micros,
    bit: spec?.kind === "testBit" ? String(spec.bit) : "",
    code: spec?.kind === "code" ? spec.lines.join("\n") : "",
  };
}

export type Fields = ReturnType<typeof fields>;

function integer(value: string, name: string, max: number) {
  if (!/^\d+$/.test(value) || Number(value) > max) {
    throw new Error(name + " must be a whole number between 0 and " + max + ".");
  }
  return Number(value);
}

export function valueLimit(port: string, target: FlowTarget) {
  return port === "PORTA" ? (target === "PIC16F73" ? 63 : 31) : 255;
}

function updated(spec: BlockSpec, draft: Fields, target: FlowTarget): BlockSpec {
  const { port, variable, micros } = draft;
  switch (spec.kind) {
    case "delay": return { kind: "delay", duration: integer(draft.duration, "Duration", 0xffffffff), micros };
    case "code": return { kind: "code", lines: draft.code.split("\n") };
    case "testBit": return { kind: "testBit", variable, bit: integer(draft.bit, "Bit", 7) };
    case "assign": return { kind: "assign", variable, value: integer(draft.value, "Value", 255) };
    case "copy":
    case "add": return { kind: spec.kind, variable, source: draft.source };
    case "read":
    case "writeVariable": return { kind: spec.kind, port, mask: integer(draft.mask, "Mask", 255), variable };
    case "write": return { kind: "write", port, mask: integer(draft.mask, "Mask", 255),
      value: integer(draft.value, "Value", valueLimit(port, target)) };
    default: return spec;
  }
}

export function changes(block: FlowBlock, draft: Fields, target: FlowTarget): FlowAction[] {
  const before = fields(block);
  const actions: FlowAction[] = [];
  if (block.spec && (Object.keys(before) as (keyof Fields)[]).some(k => k !== "label" && before[k] !== draft[k])) {
    actions.push({ type: "update", id: block.id, block: updated(block.spec, draft, target) });
  }
  if (draft.label !== block.userLabel) { actions.push({ type: "label", id: block.id, text: draft.label }); }
  return actions;
}
