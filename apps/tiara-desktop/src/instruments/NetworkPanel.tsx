import { useId, useState } from "react";
import { Rsx } from "./Rsx";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import type { NetworkControl, NetworkSettings } from "./networkTypes";
import "./controls/controls.css";
import "./receiver.css";
import "./network.css";
import "./NetworkLimits.css";

type NetworkCommand = "Sweep" | "Retry"
  | { Control: NetworkControl | "calibrate" | "reset" }
  | { Change: Partial<NetworkSettings> };

function Analyzer({ sheet, prefs }: PanelProps<"network">)
{
  const id = useId();
  const { port, channels } = useVoltagePorts(sheet, 2);
  const { panel, settings, change, send, error, retry, view } = useBench("network", sheet, prefs, { type: "waveform" }, channels);
  const [busy, setBusy] = useState(false);

  async function dispatch(command: NetworkCommand) {
    if (command === "Retry") return retry();
    if (command === "Sweep") {
      setBusy(true);
      try { await send("sweep"); }
      finally { setBusy(false); }
    } else if ("Change" in command) await change(command.Change);
    else await send(command.Control);
  }

  return <Rsx view="NetworkPanel" send={dispatch} snapshot={{
    id, panel, settings, connected: channels.length === 2, busy, error, retry: view.state === "error",
  }} slots={{ ports: <>{port(0, "Port 1")}{port(1, "Port 2")}</> }} />;
}

export const NetworkPanel = benchPanel("network", "Network analyzer", "2 ports", Analyzer);
