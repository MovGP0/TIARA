import { Rsx } from "../instruments/Rsx";
import type { DesignPreview } from "./types";
import "./design-tool.css";

export function ComponentChanges({ changes }: { changes: DesignPreview["changes"] })
{
  return <Rsx view="ComponentChanges" snapshot={changes} />;
}
