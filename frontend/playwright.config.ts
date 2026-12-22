import { defineConfig } from "@playwright/test";

// The built SPA served by the real backend. `just test-e2e` builds both first.
export default defineConfig({
  testDir: "./e2e",
  use: {
    baseURL: "http://127.0.0.1:3011",
    channel: "chrome",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "../scripts/e2e-server.sh",
    url: "http://127.0.0.1:3011/status",
    reuseExistingServer: false,
  },
});
