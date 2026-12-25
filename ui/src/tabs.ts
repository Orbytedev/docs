import { read, write } from "./storage";

interface Tab {
  name: string;
  button: HTMLButtonElement;
  panel: HTMLElement;
}

interface Group {
  element: Element;
  titles: string;
  key: string;
  tabs: Tab[];
}

function show(group: Group, shown: Tab): void {
  for (const tab of group.tabs) {
    const selected = tab === shown;
    tab.button.setAttribute("aria-selected", String(selected));
    tab.button.tabIndex = selected ? 0 : -1;
    tab.panel.hidden = !selected;
  }
}

function showName(group: Group, name: string | null): void {
  const tab = group.tabs.find((tab) => tab.name === name);
  if (tab) show(group, tab);
}

function choose(groups: Group[], group: Group, tab: Tab): void {
  const top = tab.button.getBoundingClientRect().top;
  show(group, tab);
  for (const other of groups) {
    if (other !== group && other.key === group.key) showName(other, tab.name);
  }
  write(group.key, tab.name);
  window.scrollBy(0, tab.button.getBoundingClientRect().top - top);
}

function neighbour(tabs: Tab[], index: number, key: string): Tab | undefined {
  switch (key) {
    case "ArrowRight":
      return tabs[(index + 1) % tabs.length];
    case "ArrowLeft":
      return tabs.at(index - 1);
    case "Home":
      return tabs[0];
    case "End":
      return tabs.at(-1);
    default:
      return undefined;
  }
}

function modified(event: KeyboardEvent | MouseEvent): boolean {
  return event.altKey || event.ctrlKey || event.metaKey || event.shiftKey;
}

function build(element: Element, number: number, groups: Group[]): Group {
  const list = document.createElement("div");
  list.className = "tab-list";
  list.setAttribute("role", "tablist");
  const panels = [...element.querySelectorAll<HTMLElement>(":scope > .tab")];
  const titles: string[] = [];
  const tabs = panels.map((panel, index) => {
    const title = panel.querySelector(":scope > .tab-title")?.textContent ?? "";
    const button = document.createElement("button");
    button.type = "button";
    button.id = `tab-${number}-${index}`;
    button.textContent = title;
    button.setAttribute("role", "tab");
    button.setAttribute("aria-controls", `tab-panel-${number}-${index}`);
    panel.id = `tab-panel-${number}-${index}`;
    panel.tabIndex = 0;
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", button.id);
    list.append(button);
    const name = JSON.stringify([title, titles.filter((earlier) => earlier === title).length]);
    titles.push(title);
    return { name, button, panel };
  });
  const sorted = JSON.stringify([...titles].sort());
  const depth = groups.filter(
    (outer) => outer.titles === sorted && outer.element.contains(element),
  ).length;
  const group = { element, titles: sorted, key: `tabs:${depth}:${sorted}`, tabs };
  tabs.forEach((tab, index) => {
    tab.button.addEventListener("click", () => choose(groups, group, tab));
    tab.button.addEventListener("keydown", (event) => {
      if (modified(event)) return;
      const next = neighbour(tabs, index, event.key);
      if (!next) return;
      event.preventDefault();
      next.button.focus();
      choose(groups, group, next);
    });
  });
  element.prepend(list);
  element.classList.add("tabs-ready");
  return group;
}

function target(hash: string): HTMLElement | null {
  try {
    return document.getElementById(decodeURIComponent(hash.slice(1)));
  } catch {
    return null;
  }
}

function reveal(groups: Group[], element: HTMLElement): void {
  for (const group of groups) {
    const tab = group.tabs.find((tab) => tab.panel.contains(element));
    if (tab) show(group, tab);
  }
}

export function setUpTabs(): void {
  const groups: Group[] = [];
  document.querySelectorAll(".tabs").forEach((element, number) => {
    groups.push(build(element, number, groups));
  });
  for (const group of groups) {
    const first = group.tabs[0];
    if (first) show(group, first);
    showName(group, read(group.key));
  }
  const follow = () => {
    const element = target(location.hash);
    if (!element) return;
    reveal(groups, element);
    element.scrollIntoView();
  };
  follow();
  window.addEventListener("hashchange", follow);
  document.addEventListener("click", (event) => {
    if (event.defaultPrevented || modified(event)) return;
    const link = event.target instanceof Element ? event.target.closest("a") : null;
    const samePage = link && link.pathname === location.pathname;
    const element = samePage ? target(link.hash) : null;
    if (element) reveal(groups, element);
  });
}
