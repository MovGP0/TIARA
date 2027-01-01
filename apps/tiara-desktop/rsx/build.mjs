import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const tool = name => execFileSync("rustup", ["which", name], { cwd: root, encoding: "utf8" }).trim();
const options = { cwd: root, stdio: "inherit", env: { ...process.env, RUSTC: process.env.RUSTC || tool("rustc") } };
const target = "wasm32-unknown-unknown";
const directory = process.env.CARGO_TARGET_DIR || "target";
execFileSync(tool("cargo"), ["build", "--locked", "--release", "--target", target, "--target-dir", directory, "-p", "tiara-rsx"], options);
execFileSync("wasm-bindgen", ["--target", "web", "--remove-name-section", "--out-dir", fileURLToPath(new URL("./pkg", import.meta.url)),
  join(directory, target, "release", "tiara_rsx.wasm")], options);
