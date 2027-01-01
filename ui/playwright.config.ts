import { defineConfig } from "@playwright/test";

const url = "http://127.0.0.1:4173";

export default defineConfig({
  testDir: "tests",
  forbidOnly: !!process.env.CI,
  reporter: "list",
  use: { baseURL: url },
  webServer: {
    command: "cargo run --locked -p docbinder-cli -- serve ui/tests/fixtures --port 4173",
    cwd: "..",
    url,
    timeout: 600_000,
  },
});
