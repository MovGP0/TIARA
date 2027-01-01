import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  workers: 2,
  timeout: 20_000,
  use: { baseURL: "http://127.0.0.1:1420", headless: true, viewport: { width: 1440, height: 960 } },
  webServer: [
    { command: "npm run dev", url: "http://127.0.0.1:1420", reuseExistingServer: false, timeout: 180_000 },
    { command: "npm run build && vite preview --host 127.0.0.1 --port 1422 --strictPort", url: "http://127.0.0.1:1422", reuseExistingServer: false, timeout: 180_000 },
  ],
});
