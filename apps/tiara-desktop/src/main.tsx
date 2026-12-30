import { createRoot } from "react-dom/client";
import { Workbench } from "./Workbench";
import { Detached } from "./docking/Detached";
import { desktop } from "./docking/ipc";
import "./workbench.css";

const root = document.getElementById("root");
if (!root) { throw new Error("The workbench root is missing"); }
const detached = new URLSearchParams(location.search).get("detached");
createRoot(root).render(desktop && detached && /^(document-\d+|python|pcb|gerber)$/.test(detached)
  ? <Detached id={detached} /> : <Workbench />);
