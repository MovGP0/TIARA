import { createRoot } from "react-dom/client";
import { Workbench } from "./Workbench";
import "./workbench.css";

const root = document.getElementById("root");
if (!root) { throw new Error("The workbench root is missing"); }
createRoot(root).render(<Workbench />);
