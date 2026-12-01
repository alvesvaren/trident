import { defineConfig, devices } from "@playwright/test";
import { target } from "./driver";

const PORT = 4173;

/** CI builds the app in its own step, so the server only has to serve it there. */
const serve = `${process.env.CI ? "" : "pnpm build && "}pnpm preview --port ${PORT} --strictPort`;

/** Where each implementation lives. */
const servers = {
  old: { command: serve, cwd: "../.." },
  new: { command: serve, cwd: "../web" },
} as const;

export default defineConfig({
  testDir: "./tests",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["github"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://localhost:${PORT}`,
    trace: "retain-on-failure",
    viewport: { width: 1400, height: 900 },
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 1400, height: 900 },
        launchOptions: { executablePath: process.env.PLAYWRIGHT_CHROMIUM_PATH || undefined },
      },
    },
  ],
  webServer: {
    ...servers[target],
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
    timeout: 300_000,
  },
});
