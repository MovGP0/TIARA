// Scope the editor channel to this workbench, even when multiple TIARA
// instances use the same local origin.
export const pythonDockId = Array.from(crypto.getRandomValues(new Uint8Array(16)),
  byte => byte.toString(16).padStart(2, "0")).join("");
