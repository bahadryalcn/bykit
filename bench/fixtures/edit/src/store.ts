export function createStore<T>(initial: T) {
  let state = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => state,
    set(next: T) {
      state = next;
      listeners.forEach((l) => l());
    },
    subscribe(l: () => void) {
      listeners.add(l);
      return () => listeners.delete(l);
    },
  };
}

export function loadSettings(raw: string): Settings {
  const parsed = JSON.parse(raw);
  const theme = parsed.theme === "dark" ? "dark" : "light";
  const density = parsed.density ?? "normal";
  const fontSize = Number(parsed.fontSize);
  if (Number.isNaN(fontSize)) {
    return { theme, density, fontSize: 14 };
  }
  const clamped = Math.min(Math.max(fontSize, 10), 24);
  return { theme, density, fontSize: clamped };
}

export type Settings = { theme: string; density: string; fontSize: number };
