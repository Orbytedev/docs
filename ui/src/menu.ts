import { read, write } from "./storage";

function closedGroups(key: string): Set<string> {
  try {
    const stored: unknown = JSON.parse(read(key) ?? "[]");
    return new Set(Array.isArray(stored) ? stored.filter((item) => typeof item === "string") : []);
  } catch {
    return new Set();
  }
}

function path(group: Element): string {
  const titles: string[] = [];
  for (let at: Element | null = group; at; at = at.parentElement?.closest("details") ?? null) {
    titles.unshift(at.querySelector(":scope > summary")?.textContent ?? "");
  }
  return JSON.stringify(titles);
}

function rememberGroups(menu: Element): void {
  const key = `menu:${location.pathname.split("/")[1]}`;
  const closed = closedGroups(key);
  for (const group of menu.querySelectorAll("details")) {
    const name = path(group);
    if (closed.has(name) && !group.querySelector("[aria-current='page']")) group.open = false;
    group.querySelector(":scope > summary")?.addEventListener("click", () => {
      const latest = closedGroups(key);
      if (group.open) latest.add(name);
      else latest.delete(name);
      write(key, JSON.stringify([...latest]));
    });
  }
}

function closeOnEscape(sidebar: Element): void {
  const toggle = sidebar.querySelector<HTMLInputElement>(".menu-toggle");
  sidebar.addEventListener("keydown", (event) => {
    if (!toggle?.checked || (event as KeyboardEvent).key !== "Escape") return;
    toggle.checked = false;
    toggle.focus();
  });
}

export function setUpMenu(): void {
  const sidebar = document.querySelector(".sidebar");
  if (!sidebar) return;
  rememberGroups(sidebar);
  closeOnEscape(sidebar);
}
