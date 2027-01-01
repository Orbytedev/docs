export function read(key: string): string | null {
  try {
    return localStorage.getItem(`docbinder:${key}`);
  } catch {
    return null;
  }
}

export function write(key: string, value: string): void {
  try {
    localStorage.setItem(`docbinder:${key}`, value);
  } catch {
    return;
  }
}
