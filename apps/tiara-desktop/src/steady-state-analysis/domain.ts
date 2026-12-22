import type { SteadyStateDraft } from "./types";

export function integrationOrders(method: SteadyStateDraft["integrationMethod"]): number[]
{
  return Array.from({ length: method === "trapezoidal" ? 2 : 6 }, (_, index) => index + 1);
}

export function chooseIntegration(current: SteadyStateDraft, method: SteadyStateDraft["integrationMethod"]): SteadyStateDraft
{
  return { ...current, integrationMethod: method, integrationOrder: 2 };
}
