import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const [packages, out] = process.argv.slice(2);
if (!packages || !out) throw new Error("Usage: node build.mjs <artifact directory> <new site directory>");
const local = path => fileURLToPath(new URL(path, import.meta.url));
const { version } = JSON.parse(readFileSync(local("../src-tauri/tauri.conf.json"), "utf8"));
if (!/^\d+\.\d+\.\d+([-+][\w.-]+)?$/.test(version)) throw new Error("Invalid TIARA version");

// Start with an empty directory. Never publish an artifact tree or original filenames.
mkdirSync(out);
const sums = [];
let html = readFileSync(local("index.html"), "utf8").replaceAll("{{version}}", version);
for (const [os, extension] of [["windows", "exe"], ["linux", "deb"], ["macos", "dmg"]]) {
  const links = [];
  for (const cpu of ["x64", "arm64"]) {
    const target = os + "-" + cpu;
    const directory = join(packages, "tiara-" + target);
    const files = readdirSync(directory, { withFileTypes: true });
    if (files.length !== 1 || !files[0].isFile() || !files[0].name.endsWith("." + extension)
        || !files[0].name.includes("_" + version + "_")) {
      throw new Error("Expected one " + version + " ." + extension + " package for " + target);
    }
    const source = join(directory, files[0].name);
    const size = statSync(source).size;
    if (!size) throw new Error("Empty " + target + " package");
    const filename = `TIARA-${version}-${target}.${extension}`;
    const dest = join(out, filename);
    copyFileSync(source, dest);
    sums.push(createHash("sha256").update(readFileSync(dest)).digest("hex") + "  " + filename);
    const label = cpu === "x64" ? "x64" : "ARM64";
    links.push(`<a href="${filename}" download aria-label="Download TIARA for ${os} ${label}">${label}<small>${(size / 1e6).toFixed(1)} MB</small><svg aria-hidden="true"><use href="#arrow"/></svg></a>`);
  }
  html = html.replace("{{" + os + "}}", links.join("\n"));
}
for (const name of ["tiara.svg", "icon.svg"]) copyFileSync(local("../src/brand/" + name), join(out, name));
writeFileSync(join(out, "SHA256SUMS.txt"), sums.join("\n") + "\n");
writeFileSync(join(out, "index.html"), html);
