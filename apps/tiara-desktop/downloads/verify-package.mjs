import { readFileSync } from "node:fs";

// Tauri 2 stamps the first bundle token while packaging, then restores
// the standalone executable. Compare in memory without modifying either file.
const [format, original, packaged] = process.argv.slice(2);
if (format !== "NSS" && format !== "DEB") throw new Error("Expected NSS or DEB");
const expected = readFileSync(original);
const marker = "__TAURI_BUNDLE_TYPE_VAR_";
const offset = expected.indexOf(marker + "UNK");
if (offset < 0) throw new Error("No Tauri bundle token in " + original);
expected.write(format, offset + marker.length, "ascii");
if (!expected.equals(readFileSync(packaged))) throw new Error("Unexpected binary in " + packaged);
