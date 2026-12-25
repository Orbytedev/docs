import { expect, test as base } from "@playwright/test";

export const install = "/sample/1.0/setup/01-install";
export const flash = "/sample/1.0/setup/02-flash";
export const radio = "/sample/1.0/radio/01-api";
export const shells = "/sample/1.0/setup/03-shells";

export const test = base.extend<{ onlyLocal: void }>({
  onlyLocal: [
    async ({ context, baseURL }, use) => {
      const outside: string[] = [];
      const errors: string[] = [];
      context.on("request", (request) => {
        if (new URL(request.url()).origin !== baseURL) outside.push(request.url());
      });
      context.on("weberror", (error) => errors.push(error.error().message));
      await use();
      expect(outside).toEqual([]);
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };
