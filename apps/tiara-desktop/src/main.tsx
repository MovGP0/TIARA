import { createRoot } from "react-dom/client";
import { Workbench } from "./Workbench";
import { DetachedToolWindow } from "./docking/ToolWindowHost";
import { Detached } from "./docking/Detached";
import { desktop } from "./docking/ipc";
import "./workbench.css";

const root = document.getElementById("root");
if (!root) { throw new Error("The workbench root is missing"); }
const detached = new URLSearchParams(location.search).get("detached");
createRoot(root).render(desktop && detached && /^instrument-[a-f0-9]{32}$/.test(detached)
  ? <DetachedToolWindow id={detached} /> : desktop && detached && /^(document-\d+|python|pcb|gerber)$/.test(detached)
  ? <Detached id={detached} /> : <Workbench />);
