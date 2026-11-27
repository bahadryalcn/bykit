#!/usr/bin/env python3
"""Regenerate bench/fixtures/ (synthetic, deterministic). Run: python bench/gen_fixtures.py

Writes:
  fixtures/edit/<files>        files the edit tasks operate on
  fixtures/edit_tasks.json     task specs (neutral: path + old/new pairs)
  fixtures/read/...            tree, package.json, locales for the read tasks
All content is invented; nothing is copied from a real project.
"""
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "fixtures"


def put(rel: str, text: str, crlf: bool = False) -> None:
    p = ROOT / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    data = text.replace("\n", "\r\n") if crlf else text
    p.write_bytes(data.encode("utf-8"))


HEADER = '''import { useState } from "react";
import { Button } from "../shared/Button";

export function Header({ title }: { title: string }) {
  const [open, setOpen] = useState(false);
  return (
    <header className="header">
      <h1>{title}</h1>
      <Button onClick={() => setOpen(!open)}>Menu</Button>
      {open ? <nav className="nav">links</nav> : null}
    </header>
  );
}
'''

PANEL = '''import {
  type ReactNode,
  useEffect,
  LoaderCircle,
  Check,
  X,
} from "../shared/icons";
import { Card } from "../shared/Card";

export function Panel({ children }: { children: ReactNode }) {
  useEffect(() => {
    document.title = "Panel";
  }, []);
  return <Card>{children}</Card>;
}
'''

STORE_BEFORE = '''export function createStore<T>(initial: T) {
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
'''

LOAD_OLD = STORE_BEFORE[STORE_BEFORE.index("export function loadSettings"):STORE_BEFORE.index("\nexport type Settings")]
LOAD_NEW = '''export function loadSettings(raw: string): Settings {
  let parsed: Record<string, unknown> = {};
  try {
    parsed = JSON.parse(raw);
  } catch {
    parsed = {};
  }
  const theme = parsed.theme === "dark" ? "dark" : "light";
  const density = typeof parsed.density === "string" ? parsed.density : "normal";
  const fontSize = clampFont(Number(parsed.fontSize));
  return { theme, density, fontSize };
}

function clampFont(n: number): number {
  return Number.isNaN(n) ? 14 : Math.min(Math.max(n, 10), 24);
}
'''

LIST = '''export function Rows({ itemList }: { itemList: string[] }) {
  const total = itemList.length;
  const first = itemList[0] ?? "";
  const last = itemList[itemList.length - 1] ?? "";
  return (
    <ul data-total={total} data-first={first} data-last={last}>
      {itemList.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}
'''

API = '''import type { User } from "./types";

export async function fetchUser(id: string): Promise<User> {
  const res = await fetch(`/api/users/${id}`);
  if (!res.ok) throw new Error("request failed");
  return (await res.json()) as User;
}
'''
TYPES = '''export type User = {
  id: string;
  name: string;
};
'''

LEGACY = '''export const LIMITS = {
  retries: 3,
  timeoutMs: 5000,
};

export function backoff(attempt: number): number {
  return Math.min(1000 * 2 ** attempt, 30000);
}

export function describe(attempt: number): string {
  return "attempt " + attempt;
}
'''

STRINGS = r'''export const MESSAGES = {
  greeting: "Hello, world",
  path: "C:\\temp\\out.txt",
  multi: "line one\nline two",
  accent: "café — naïve",
  quote: 'say "hi" to it\'s owner',
};
'''

TEST = '''import { describe, expect, it } from "vitest";
import { add } from "./math";

describe("add", () => {
  it("adds", () => {
    expect(add(1, 2)).toBe(3);
  });
});
'''

edit_files = {
    "src/Header.tsx": (HEADER, False),
    "src/Panel.tsx": (PANEL, False),
    "src/store.ts": (STORE_BEFORE, False),
    "src/Rows.tsx": (LIST, False),
    "src/api.ts": (API, False),
    "src/types.ts": (TYPES, False),
    "src/legacy.ts": (LEGACY, True),
    "src/strings.ts": (STRINGS, False),
    "src/math.test.ts": (TEST, False),
}

tasks = [
    {"id": "one-line", "desc": "single line change",
     "edits": [{"path": "src/Header.tsx", "kind": "replace",
                "old": '<Button onClick={() => setOpen(!open)}>Menu</Button>',
                "new": '<Button onClick={() => setOpen((v) => !v)}>Menu</Button>'}]},
    {"id": "imports", "desc": "drop three import specifiers",
     "edits": [{"path": "src/Panel.tsx", "kind": "replace", "old": "  type ReactNode,\n", "new": ""},
               {"path": "src/Panel.tsx", "kind": "replace", "old": "  LoaderCircle,\n", "new": ""},
               {"path": "src/Panel.tsx", "kind": "replace", "old": "  Check,\n  X,\n", "new": "  Check,\n"}]},
    {"id": "block", "desc": "rewrite a 17-line function",
     "edits": [{"path": "src/store.ts", "kind": "replace", "old": LOAD_OLD, "new": LOAD_NEW}]},
    {"id": "rename-all", "desc": "rename an identifier (6 occurrences)",
     "edits": [{"path": "src/Rows.tsx", "kind": "all", "old": "itemList", "new": "entries"}]},
    {"id": "two-files", "desc": "edit two files",
     "edits": [{"path": "src/types.ts", "kind": "replace", "old": "  name: string;\n", "new": "  name: string;\n  email: string;\n"},
               {"path": "src/api.ts", "kind": "replace", "old": 'throw new Error("request failed");',
                "new": 'throw new Error(`request failed: ${res.status}`);'}]},
    {"id": "crlf", "desc": "two changes in a CRLF file", "py_style": "text",
     "edits": [{"path": "src/legacy.ts", "kind": "replace", "old": "  retries: 3,\n  timeoutMs: 5000,\n",
                "new": "  retries: 5,\n  timeoutMs: 8000,\n"},
               {"path": "src/legacy.ts", "kind": "replace", "old": '  return "attempt " + attempt;\n',
                "new": "  return `attempt ${attempt}`;\n"}]},
    {"id": "escapes", "desc": "string literals with backslashes, quotes, unicode",
     "edits": [{"path": "src/strings.ts", "kind": "replace", "old": 'multi: "line one\\nline two",\n',
                "new": 'multi: "line one\\nline two\\nline three",\n'},
               {"path": "src/strings.ts", "kind": "replace", "old": 'accent: "café — naïve",',
                "new": 'accent: "café — naïve → ok",'}]},
    {"id": "append", "desc": "append a test case",
     "edits": [{"path": "src/math.test.ts", "kind": "append",
                "new": '\ndescribe("add negatives", () => {\n  it("adds", () => {\n    expect(add(-1, -2)).toBe(-3);\n  });\n});\n'}]},
]


def build_edit() -> None:
    for rel, (text, crlf) in edit_files.items():
        put("edit/" + rel, text, crlf)
    (ROOT / "edit_tasks.json").write_text(json.dumps(tasks, indent=1, ensure_ascii=False), encoding="utf-8")


def build_read() -> None:
    names = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliet",
             "Kilo", "Lima", "Mike", "November", "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango",
             "Uniform", "Victor", "Whiskey", "Xray", "Yankee", "Zulu"]
    for i, n in enumerate(names):
        body = ['import { useTranslation } from "react-i18next";',
                'import { Card } from "../shared/Card";', "",
                f"export function {n}Panel() {{",
                "  const { t } = useTranslation();",
                "  return ("]
        for j in range(3 + i % 4):
            body.append(f'    <Card title={{t("{n.lower()}.title{j}")}}>{{t("{n.lower()}.body{j}")}}</Card>')
        body += ["  );", "}", ""]
        put(f"read/src/features/{n.lower()}/{n}Panel.tsx", "\n".join(body))
        put(f"read/src/features/{n.lower()}/{n}Panel.test.tsx",
            f'import {{ {n}Panel }} from "./{n}Panel";\n// useTranslation is mocked globally\nit("renders", () => {{ {n}Panel(); }});\n')
    pkg = {"name": "synthetic-app", "version": "1.4.2", "private": True, "type": "module",
           "scripts": {"dev": "vite", "build": "tsc -b && vite build", "test": "vitest run",
                       "lint": "eslint .", "typecheck": "tsc --noEmit", "preview": "vite preview"},
           "dependencies": {f"dep-{k}": f"^{k % 5}.{k}.0" for k in range(30)},
           "devDependencies": {f"dev-{k}": f"^{k % 4}.{k}.1" for k in range(25)},
           "engines": {"node": ">=20"}}
    put("read/package.json", json.dumps(pkg, indent=2) + "\n")
    en = {f"Label {k}": f"Label {k}" for k in range(50)}
    en.update({"Save": "Save", "Copy link": "Copy link", "Cancel": "Cancel", "Delete": "Delete",
               "Rename": "Rename", "Share": "Share", "Undo": "Undo"})
    de = {k: "de:" + v for k, v in en.items()
          if k not in ("Rename", "Share", "Undo", "Label 7", "Label 19", "Label 33", "Label 41")}
    fr = {k: "fr:" + v for k, v in en.items() if k not in ("Copy link", "Label 3", "Label 12", "Label 48")}
    fr["Archive"] = "fr:Archive"
    for name, d in (("en", en), ("de", de), ("fr", fr)):
        put(f"read/locales/{name}.json", json.dumps(d, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    if ROOT.exists():
        shutil.rmtree(ROOT)
    build_edit()
    build_read()
    print("fixtures written to", ROOT)
