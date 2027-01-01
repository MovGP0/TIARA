// Node's synchronous domain tests load the same binary as the webview.
import { readFileSync } from "node:fs";
import { initSync } from "./pkg/tiara_rsx.js";

initSync({ module: readFileSync(new URL("./pkg/tiara_rsx_bg.wasm", import.meta.url)) });
