import { useEffect, useState } from "react";
import { DetachedPython } from "../python-shell/DetachedPython";
import { useTheme } from "../workbenchTheme";
import { CircuitPane } from "./CircuitPane";
import { DetachedPanel } from "./DetachedPanel";
import { dockDone, watchDock } from "./ipc";

export function Detached({ id }: { id: string }) {
  const [revision, bump] = useState(0);
  const [error, setError] = useState("");
  useEffect(() => watchDock("refresh", changed => { if (changed === id) { bump(n => n + 1); } }, setError), [id]);
  const onRedock = () => { void dockDone(id).catch(why => setError(String(why))); };
  return <div className="workbench detached-editor" data-theme={useTheme()}>
    {error && <div role="alert" className="dialog-error">{error}</div>}
    {id === "pcb" || id === "gerber" ? <DetachedPanel id={id} /> :
      id === "python" ? <DetachedPython onRedock={onRedock} /> :
      <CircuitPane id={id} onRedock={onRedock} revision={revision} />}
  </div>;
}
