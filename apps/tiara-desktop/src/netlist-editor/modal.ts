import type { NetlistEditorInfo, NetlistModalKind, NetlistModalRequest } from "./types.ts";

export function hasNetlistModal(info: NetlistEditorInfo): boolean
{
  return !!info.parameters || !!info.modalRequest || !!info.optionsRequest;
}

export function netlistModal(info: NetlistEditorInfo, kind?: NetlistModalKind): NetlistModalRequest | null
{
  const request = info.modalRequest ?? (info.optionsRequest
    ? { kind: "options" as const, request: info.optionsRequest, generation: info.generation } : null);
  return request && (!kind || request.kind === kind) ? request : null;
}
