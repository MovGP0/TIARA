import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const tool = name => execFileSync("rustup", ["which", name], { cwd: root, encoding: "utf8" }).trim();
const options = { cwd: root, stdio: "inherit", env: { ...process.env, RUSTC: process.env.RUSTC || tool("rustc") } };
const target = "wasm32-unknown-unknown";
const profile = process.argv[2] ?? "dev-inc";
if (!["dev-inc", "dev", "release"].includes(profile)) {
  throw new Error(`Unknown RSX build profile: ${profile}`);
}
const directory = process.env.CARGO_TARGET_DIR || "target";
const output = profile === "dev" ? "debug" : profile;
const symbols = profile === "dev" ? ["--keep-debug", "--debug"] : ["--remove-name-section"];

execFileSync(tool("cargo"), [
  "build", "--locked", "--profile", profile, "--target", target,
  "--target-dir", directory, "-p", "tiara-rsx-bundle",
], options);
execFileSync("wasm-bindgen", [
  "--target", "web", ...symbols, "--out-name", "tiara_rsx",
  "--out-dir", fileURLToPath(new URL("./pkg", import.meta.url)),
  join(directory, target, output, "tiara_rsx_bundle.wasm"),
], options);
