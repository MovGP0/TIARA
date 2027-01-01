import { useId } from "react";
import { benchPanel, useVoltagePorts, type PanelProps } from "../BenchPanel";
import { useBench } from "../useBench";
import { useUnit } from "../DeviceContext";
import { Rsx } from "../Rsx";
import type { RFSettings, RFScanEvent } from "../rfTypes";
import type { BenchKey } from "../benchTypes";
import type { RFTrainSettings } from "../rfTrainList";
import "./rf-panel.css";
import "./rf-train.css";

type ChangeCommand = { type: "change"; value: Partial<RFSettings> };
type RfCommand = ChangeCommand | { type: "send"; value: BenchKey } | { type: "retry" };
type SweepCommand = ChangeCommand | { type: "scan"; value: RFScanEvent };

function Source({ sheet, prefs }: PanelProps<"rf">) {
  const id = useId();
  const legacy = useUnit()?.part.pins.length === 2;
  const { port, channels } = useVoltagePorts(sheet, legacy ? 1 : 2);
  const { panel, settings, change, send, error, retry, view } = useBench("rf", sheet, prefs, { type: "waveform" }, channels);
  const disabled = !panel;
  function dispatch(command: RfCommand) {
    switch (command.type) {
      case "send": return send(command.value);
      case "change": return change(command.value);
      case "retry": return retry();
    }
  }

  return <Rsx view="RfGenerator" send={dispatch}
    snapshot={{ id, settings, panel, channels, legacy, error, retry: view.state === "error" }} slots={{
      level: <Rsx view="RfLevel" send={change} snapshot={{
        id, disabled, level: settings.level ?? undefined, levelDbm: settings.levelDbm,
      }} />,
      train: <Rsx view="RfTrain" send={(train: RFTrainSettings) => change({ train })}
        snapshot={{ train: settings.train ?? undefined, disabled: disabled || !!settings.pulse?.external }} />,
      sweep: <Rsx view="RfSweep" snapshot={{
        id, settings, disabled, point: panel?.enabled ? panel.point : null, scan: panel?.scan,
      }} send={(command: SweepCommand) =>
        command.type === "scan" ? send({ scan: command.value }) : change(command.value)} />,
      port: port(0, "RF out", false),
      lfPort: legacy ? null : port(1, "LF out", false, "LF return"),
    }} />;
}

export const RFPanel = benchPanel("rf", "RF signal generator", "DSG815 · 1.5 GHz", Source);
