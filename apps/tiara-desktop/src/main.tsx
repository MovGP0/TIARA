import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Snapshot } from "./types";
import "./instruments/rsx.css";
import "./workbench.css";

const element = document.getElementById("root");
if (!element) { throw new Error("The workbench root is missing"); }
const root = createRoot(element);

// Keep the last native connections inspectable without starting a measurement
// when the webview cannot load the Rust runtime.
async function unavailable(reason: unknown) {
  const sheet = isTauri() ? await invoke<Snapshot>("snapshot").catch(() => undefined) : undefined;
  const meter = sheet?.quickMeters?.find(item => sheet.selected.length === 1 && sheet.selected[0] === item.id);
  const label = sheet?.parts.find(part => part.id === meter?.id)?.label;
  const title = meter?.device === "voltmeter" ? "Voltmeter" : "Ammeter";
  function show(open: boolean) {
    root.render(<main>
      <h1>TIARA</h1>
      <p>Could not load the workbench. {String(reason)}</p>
      <button onClick={() => location.reload()}>Retry</button>
      {meter && (open ? <section className="vi-panel" aria-label={title + " " + label}>
        <h2>{title} {label}</h2>
        <p role="alert">Could not load the instrument display.</p>
        <p>{meter.error ?? meter.branch ?? [meter.positive, meter.reference].join(" – ")}</p>
        <button onClick={() => show(false)}>Close meter {label}</button>
      </section> : <button onClick={() => show(true)}>Open {meter.device}</button>)}
    </main>);
  }
  show(false);
}

async function start() {
  const { desktop } = await import("./docking/ipc");
  const id = desktop && new URLSearchParams(location.search).get("detached");
  if (id && /^(instrument|editor)-[a-f0-9]{32}$/.test(id)) {
    const { DetachedTabWindow } = await import("./docking/ToolWindowHost");
    root.render(<DetachedTabWindow id={id} />);
  } else if (id && /^(document-\d+|python|pcb|gerber)$/.test(id)) {
    const { Detached } = await import("./docking/Detached");
    root.render(<Detached id={id} />);
  } else {
    const { Workbench } = await import("./Workbench");
    root.render(<Workbench />);
  }
}
void start().catch(unavailable);
