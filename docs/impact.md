# `bykit impact` and `bykit check --affected`

Conservative transitive reverse-dependency analysis for paths, lexical symbol call-site inspection, and impact-aware check selection.

---

## `bykit impact`

### Synopsis

```text
bykit impact <PATH> [SCOPE ...] [OPTIONS]
bykit impact --symbol <NAME> [PATH ...] [OPTIONS]
```

### Options

- `<PATH>` (path mode): Target file or directory to trace reverse dependencies for. Any additional positional paths limit the scan scope (defaults to `.`).
- `-s, --symbol <NAME>`: Switch to symbol mode. Reports declaration sites, likely call sites, other identifier references, and conservative dependent files of the declaring file(s). Accepts bare names (`parseCommand`) or qualified names (`Engine.run`, `Engine::run`).
- `-g, --glob <GLOB>` (alias `--include`): Filter scanned paths; prefix with `!` to exclude (repeatable).
- `-d, --depth <N>` (alias `--max-depth`): Maximum reverse-dependency hops to traverse (`1..=32`, default `4`).
- `--max-files <N>`: Maximum impacted files or match groups printed per section (`1..=500`, default `50`, or `500` with `--all`).
- `--imports`: In path mode, also list direct outgoing local imports of the target path.
- Global Bykit options: `--budget <CHARS>`, `--page <N>`, `--all`, `--json`.

### Examples

#### Path impact (direct + transitive reverse dependencies and likely tests)

```sh
bykit impact src/auth.ts
bykit impact src/auth.ts src tests --depth 3
bykit impact src/auth.ts --imports
bykit impact src/auth --glob '!*.snap'
```

Example output:

```text
target: src/auth.ts (js/ts)
direct dependents (1)
  src/middleware.ts
transitive dependents (2, max depth 3)
  src/app.ts (depth 2 via src/middleware.ts)
  tests/app.test.ts (depth 3 via src/app.ts) [test]
likely tests (1)
  tests/app.test.ts (import)
```

#### Symbol impact (declarations, likely call sites, other references, declaring-file dependents)

```sh
bykit impact --symbol parseCommand src
bykit impact --symbol Engine.run --glob '!*.test.*'
bykit impact --symbol parseCommand --json --all
```

Example output:

```text
symbol: parseCommand (heuristic lexical call-site scan)
declarations (1)
  src/parser.ts:1  export function parseCommand(raw: string): string {
likely call sites (2 in 2 files)
  src/cli.ts
    5: return parseCommand(line) + label;
  tests/cli.test.ts
    2: const out = parseCommand('ok');
other references (4 in 3 files)
  src/cli.ts
    1: import { parseCommand } from './parser';
  src/pipe.ts
    1: import { parseCommand } from './parser';
    2: export const cleanAll = (xs: string[]) => xs.map(parseCommand);
  tests/cli.test.ts
    1: import { parseCommand } from '../src/parser';
declaring-file dependents (4)
  src/cli.ts
  src/pipe.ts
  tests/cli.test.ts [test]
  src/app.ts (depth 2 via src/cli.ts)
likely tests (1)
  tests/cli.test.ts (import)
```

#### Paging and structured JSON

```sh
bykit impact src/auth.ts --budget 1200 --page 2
bykit impact src/auth.ts --json --all
```

In `--json` mode, Bykit uses its standard envelope (`output`, `page`, `pages`, `truncatedChars`, `total`, and optional `partial`) and attaches structured fields when they fit the budget (or always with `--all`):

- Path mode: `mode: "path"`, `targets`, `directDependents`, `transitiveDependents`, `likelyTests`, optional `directImports`, `maxDepth`, `depthCapped`, `cyclesDetected`, `truncatedFiles`, `conservative: true`.
- Symbol mode: `mode: "symbol"`, `symbol`, `needle`, `heuristic: true`, `declarations`, `likelyCallSites`, `otherReferences`, optional `dependentFiles`, optional `likelyTests`, `maxDepth`, `depthCapped`, `cyclesDetected`, `truncatedFiles`.

### How Discovery Works

- **Cycle-safe deterministic BFS**: Traverses incoming local dependency edges up to `--depth`, visiting each canonical file at most once at its shortest hop distance. Cycle edges are counted without looping, and output order is deterministic across runs.
- **Ignores and budgets**: Reuses Bykit's file walker (`ignore`), honoring `.gitignore` / `.ignore`, skipping `.git`, skipping binary/oversized (`> 512 KB` for graph scans, `> 1 MB` for symbol scans) files, and stopping cleanly at the scan deadline (reporting `partial`).
- **Related test classification**: Clearly separates test linkage confidence instead of conflating heuristics with proven imports:
  - `import`: test file linked via a real direct or transitive import/module edge.
  - `same package`: Go `*_test.go` file in the same package directory as an affected `.go` file.
  - `name match`: conservative language-matched filename/stem match (skipping generic stems such as `index`, `mod`, `lib`, `main`, `utils`, `common`, `types`).

---

## `bykit check --affected`

`bykit check --affected` extends `bykit check --changed` by expanding Git-changed files (staged, unstaged, and untracked non-ignored files) through conservative transitive reverse dependencies and related tests before matching each configured check's `paths` globs in `bykit.json`.

### Synopsis

```text
bykit check --affected [NAME ...] [--keep-going] [--timeout N] [--grace N] [--all] [--json]
```

`--affected` is mutually exclusive with `--changed` (passing both exits `2`). `--changed` keeps its exact direct-path behavior unchanged.

### Examples

Given `bykit.json`:

```json
{
  "checks": {
    "core": { "command": ["npm", "run", "test:core"], "paths": ["src/core/**"] },
    "app":  { "command": ["npm", "run", "test:app"],  "paths": ["src/app/**"] },
    "test": { "command": ["npm", "run", "test:e2e"],  "paths": ["tests/**"] },
    "docs": { "command": ["npm", "run", "lint:docs"], "paths": ["docs/**"] },
    "full": ["npm", "run", "typecheck"]
  }
}
```

```sh
bykit check --affected                 # runs affected checks + path-less checks when files changed
bykit check --affected --keep-going    # runs all affected checks without stopping on first failure
bykit check --affected core test       # restricts candidate checks to the named subset
```

If `src/core/math.ts` is imported by `src/app/service.ts` and `tests/service.test.ts`:
- `bykit check --changed` runs only `core` (and skips `app`, `test`, `docs`, `full`).
- `bykit check --affected` runs `core`, `app`, `test`, and `full` (path-less safe fallback), while skipping `docs`:

```text
changed: 1 file · affected: 3 files (+2 dependents/tests)
docs: skipped (no affected file matches its paths)
checks: 4 passed
...
```

### Safe Fallbacks (Never Silently Skip Necessary Checks)

`bykit check --affected` intentionally prefers running an extra check over silently skipping a necessary one:

1. **Path-less checks when files changed**: Unlike `--changed` (which skips checks with no `paths` when other checks set `paths`), `--affected` runs checks without `paths` whenever Git reports changes, because it cannot prove they are unaffected. When 0 files changed in Git and at least one check sets `paths`, nothing runs; when no candidate sets `paths`, all candidates run.
2. **Deleted or missing paths**: Deleting a file breaks on-disk target resolution for importers, so `--affected` falls back to running all candidate checks and states the reason in the header.
3. **Project/build/config manifests**: Changes to files such as `bykit.json`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `package.json`, lockfiles, `tsconfig*.json`, `pyproject.toml`, `conftest.py`, `go.mod`, `Makefile`, `CMakeLists.txt`, `*.config.{js,ts,mjs,cjs}`, or `.github/**` trigger a full safe fallback.
4. **Unsupported non-doc file types**: Pure documentation and static media leaves (`.md`, `.txt`, `.rst`, images, fonts, etc.) stay selective without triggering fallback. Other file types outside the dependency graph's supported languages (such as `.rb`, `.java`, `.sh`, `.sql`, `.yaml`, `.json`, `.css`, `.html`) trigger a safe fallback so downstream consumers are never missed.
5. **Incomplete impact scans**: If walking encounters unreadable paths, a source file exceeds the size limit, traversal hits the depth cap (`16`), or the scan deadline expires, `--affected` falls back to running all candidate checks.

---

## Supported Languages and Known Limitations

### Path Dependency Graph (`bykit impact <PATH>` and `bykit check --affected`)

Supported languages:
- **JavaScript / TypeScript** (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`): static `import ... from`, `export ... from`, side-effect `import '...'`, literal `require('...')`, literal dynamic `import('...')`, relative paths, directory `index.*`, TS extension remapping (`.js` -> `.ts`/`.tsx`), and `tsconfig.json` / `jsconfig.json` `baseUrl` / `paths` / `extends`.
- **Rust** (`.rs`): `mod name;`, `use crate::/self::/super::...`, inline `crate::`/`super::` qualified paths, nearest `Cargo.toml` `[package]`/`[lib]` crate-name imports from `tests/`/`examples/`/`benches/`, integration-test root `mod` resolution, and binary integration tests referencing `CARGO_BIN_EXE_<name>` / `cargo_bin_cmd!("<name>")`.
- **Python** (`.py`): relative and absolute `import` / `from ... import ...`, including standard `src/` layout fallback.
- **Go** (`.go`): local package imports resolved via nearest `go.mod` or relative import paths, plus same-directory whitebox `*_test.go` test linking.
- **C / C++** (`.c`, `.h`, `.cc`, `.cpp`, `.cxx`, `.hpp`, `.hh`): quoted `#include "..."` resolved relative to the file's directory, project root, or `include/`.

Known path-graph limitations:
- **Static local syntax only**: Dynamic `require(expr)`, template-interpolated `import(\`./${name}\`)`, `importlib.import_module(...)`, runtime reflection, dependency injection, macro-generated `mod`/`include!` items, `#[path = "..."]`, Rust workspace cross-crate path dependencies, Python `sys.path` mutations, Go build tags, and C/C++ angle-bracket `#include <...>` / custom `-I` compiler flags are not resolved.
- **File-level granularity**: Dependency edges connect files, not individual exported symbols.
- **Size limit**: Files larger than `512 KB` or containing NUL bytes are skipped (reported as partial in `bykit impact` and triggering safe fallback in `bykit check --affected`).

### Symbol Impact (`bykit impact --symbol NAME`)

- **Heuristic lexical analysis (not type-checked)**: Declarations reuse Bykit's multi-language outline scanner (`bykit symbol` / `bykit refs`). Call sites are identified lexically (`name(`, `name::<T>(`, `name<T>(`, `name!(`, JSX `<Name ...>`, JS tagged templates) after masking line/block comments, string literals, Python triple-quoted strings, and Rust char literals (while preserving Rust lifetimes).
- **Avoids false precision**: Same-named methods on unrelated types may appear in `likely call sites` or `other references`, and calls made through aliases, re-exports, function pointers, or interface/trait dispatch may appear under `other references` or `declaring-file dependents` rather than `likely call sites`.
