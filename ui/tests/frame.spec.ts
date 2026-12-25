import { gzipSync } from "node:zlib";

import { expect, install, test } from "./support";

test("all scripts together are under 15 KB after gzip", async ({ page, request }) => {
  await page.goto(install);
  const sources = await page
    .locator("script[src]")
    .evaluateAll((scripts) => scripts.map((script) => (script as HTMLScriptElement).src));
  expect(sources).toHaveLength(1);
  await expect(page.locator("script:not([src])")).toHaveCount(0);
  let size = 0;
  for (const source of sources) {
    size += gzipSync(await (await request.get(source)).body()).length;
  }
  expect(size).toBeGreaterThan(0);
  expect(size).toBeLessThan(15 * 1024);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } });

  test("every tab is shown under its title", async ({ page }) => {
    await page.goto(install);
    await expect(page.getByRole("tablist")).toHaveCount(0);
    for (const text of ["Run the installer.", "Open the disk image.", "Use your package"]) {
      await expect(page.getByText(text)).toBeVisible();
    }
    await expect(page.locator(".tab-title").first()).toBeVisible();
  });

  test("the menu and its groups still open and close", async ({ page }) => {
    await page.goto(install);
    const menu = page.getByRole("navigation", { name: "Docspace" });
    await page.getByText("Menu", { exact: true }).click();
    await expect(menu).toBeVisible();
    await menu.locator("summary", { hasText: "Reference" }).click();
    await expect(menu.getByRole("link", { name: "Radio guide" })).toBeHidden();
  });
});
