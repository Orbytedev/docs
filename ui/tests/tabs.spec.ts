import type { Page } from "@playwright/test";

import { expect, flash, install, test } from "./support";

const group = (page: Page, index: number) => page.getByRole("tablist").nth(index);
const tab = (page: Page, index: number, name: string) =>
  group(page, index).getByRole("tab", { name, exact: true });

test("a click shows one tab and hides the others", async ({ page }) => {
  await page.goto(install);
  await expect(tab(page, 0, "Windows")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("Run the installer.")).toBeVisible();
  await expect(page.getByText("Open the disk image.")).toBeHidden();

  await tab(page, 0, "macOS").click();
  await expect(tab(page, 0, "macOS")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "macOS" }).first()).toContainText(
    "Open the disk image.",
  );
  await expect(page.getByText("Run the installer.")).toBeHidden();
});

test("arrow keys, Home and End move between tabs", async ({ page }) => {
  await page.goto(install);
  await tab(page, 0, "Windows").focus();
  for (const [key, name] of [
    ["ArrowRight", "macOS"],
    ["ArrowRight", "Linux"],
    ["ArrowRight", "Windows"],
    ["ArrowLeft", "Linux"],
    ["Home", "Windows"],
    ["End", "Linux"],
  ] as const) {
    await page.keyboard.press(key);
    await expect(tab(page, 0, name)).toBeFocused();
    await expect(tab(page, 0, name)).toHaveAttribute("aria-selected", "true");
  }
});

test("Tab leaves the tab list for the shown panel", async ({ page }) => {
  await page.goto(install);
  await tab(page, 0, "Windows").focus();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("tabpanel", { name: "Windows" }).first()).toBeFocused();
});

test("groups with the same titles share the choice, also on other pages", async ({ page }) => {
  await page.goto(install);
  await tab(page, 0, "macOS").click();
  await expect(tab(page, 1, "macOS")).toHaveAttribute("aria-selected", "true");
  await expect(tab(page, 2, "Series 2")).toHaveAttribute("aria-selected", "true");
  await tab(page, 2, "Series 3").click();
  await expect(tab(page, 0, "macOS")).toHaveAttribute("aria-selected", "true");

  await page.goto(flash);
  await expect(tab(page, 0, "macOS")).toHaveAttribute("aria-selected", "true");
  await page.goto(install);
  await expect(tab(page, 2, "Series 3")).toHaveAttribute("aria-selected", "true");
});

test("a link to a heading inside a tab opens that tab", async ({ page }) => {
  await page.goto(`${install}#package-manager`);
  await expect(tab(page, 0, "Linux")).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("#package-manager")).toBeInViewport();

  await tab(page, 0, "Windows").click();
  await page.getByRole("link", { name: "the package manager" }).click();
  await expect(tab(page, 0, "Linux")).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("#package-manager")).toBeInViewport();
});

test("tabs inside a tab work on their own", async ({ page }) => {
  await page.goto(flash);
  await expect(page.getByRole("tablist")).toHaveCount(3);
  await tab(page, 2, "Linux").click();
  await expect(tab(page, 1, "Debug probe")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("reload the rules")).toBeVisible();
  await tab(page, 1, "Serial").click();
  await expect(page.getByText("reload the rules")).toBeHidden();
  await expect(page.getByText("Connect the serial cable.")).toBeVisible();
});

test("tabs work when storage is blocked", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "localStorage", {
      get: () => {
        throw new DOMException("blocked", "SecurityError");
      },
    });
  });
  await page.goto(install);
  await tab(page, 0, "macOS").click();
  await expect(tab(page, 1, "macOS")).toHaveAttribute("aria-selected", "true");
});
