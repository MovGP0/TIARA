import { useState } from "react";
import { usePanelState } from "../docking/panelState";
import { Rsx } from "../instruments/Rsx";
import { ForwardAnnotation } from "./ForwardAnnotation";
import type { DesignProps, Request } from "./types";

type WizardCommand = Request | { kind: "persist"; draft: unknown };

export function Wizard({ view, busy, error, close, send, active }: DesignProps)
{
  const [draft, persist] = usePanelState<unknown>("wizard.draft");
  const [response, acknowledge] = useState<{ revision: number; request: Request }>();
  async function command(request: WizardCommand)
  {
    if (request.kind === "persist") { persist(request.draft); return; }
    if (request.kind === "close") { close(); return; }
    const result = await send(request);
    if (result && (request.kind === "selectFootprint" ||
      ((request.kind === "openProject" || request.kind === "browse") && result.revision !== view.revision)))
    {
      acknowledge({ revision: result.revision, request });
    }
  }

  if (view.forward)
  {
    return active ? <ForwardAnnotation summary={view.forward} busy={busy} error={error} send={send} /> : null;
  }
  return <Rsx view="PcbWizard" send={command} snapshot={{ view, busy, error, active, draft, response }} />;
}
