import type { Page } from "@playwright/test";

import { expect, install, radio, test } from "./support";

const group = (page: Page, title: string) =>
  page
    .getByRole("navigation", { name: "Docspace" })
    .locator("details", { has: page.locator("summary", { hasText: title }) });

test("a closed group stays closed on the next page", async ({ page }) => {
  await page.goto(install);
  await expect(group(page, "Reference")).toHaveAttribute("open");
  await group(page, "Reference").locator("summary").click();
  await page.goto("/sample/1.0/setup/02-flash");
  await expect(group(page, "Reference")).not.toHaveAttribute("open");
  await expect(group(page, "Guides")).toHaveAttribute("open");

  await group(page, "Reference").locator("summary").press("Enter");
  await page.reload();
  await expect(group(page, "Reference")).toHaveAttribute("open");
});

test("the group of the current page is always open and the page is marked", async ({ page }) => {
  await page.goto(install);
  await group(page, "Guides").locator("summary").click();
  await group(page, "Reference").locator("summary").click();
  await page.reload();
  await expect(group(page, "Guides")).toHaveAttribute("open");
  await expect(group(page, "Guides").locator("[aria-current=page]")).toHaveText("Install");

  await page.goto(radio);
  await expect(group(page, "Reference")).toHaveAttribute("open");
  await expect(group(page, "Guides")).not.toHaveAttribute("open");
});

test.describe("on a 390px screen", () => {
  test.use({ viewport: { width: 390, height: 844 } });

  test("the menu opens with its button and closes with Escape", async ({ page }) => {
    await page.goto(install);
    const menu = page.getByRole("navigation", { name: "Docspace" });
    const button = page.getByRole("checkbox", { name: "Menu" });
    await expect(menu).toBeHidden();

    await page.getByText("Menu", { exact: true }).click();
    await expect(menu).toBeVisible();
    await expect(menu.locator("[aria-current=page]")).toBeVisible();

    await menu.getByRole("link", { name: "Flash" }).focus();
    await page.keyboard.press("Escape");
    await expect(menu).toBeHidden();
    await expect(button).toBeFocused();

    await page.keyboard.press("Space");
    await expect(menu).toBeVisible();
  });

  test("the page does not scroll sideways", async ({ page }) => {
    await page.goto(install);
    const width = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(width).toBeLessThanOrEqual(390);
  });
});
