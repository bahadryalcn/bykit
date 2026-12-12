# `bykit context`

Gather compact, deterministically ranked code context for a task description in a single call.

## Synopsis

```text
bykit context <TASK> [PATH ...] [OPTIONS]
```

## Options

- `<TASK>`: Task description, keywords, file hints, or exact identifiers (required, non-empty).
- `[PATH ...]`: Optional files, directories, or globs to scope the search (defaults to `.`).
- `-g, --glob <GLOB>` (alias `--include`): Filter walked paths; prefix with `!` to exclude (repeatable).
- `--max-files <N>`: Maximum ranked files to display (`1..=200`; defaults to `8`, or up to `200` with `--all`).
- `--max-tokens <N>`: Approximate local token budget (`1..=100000`; conflicts with `--all`). Uses a local heuristic with no external tokenizer or network call.
- `--tokens`: Report an approximate local token estimate in the summary header and `--json` metadata.
- `--no-deps`: Omit discovered local `imports` and `imported by` relationships.
- Global Bykit options: `--budget <CHARS>`, `--page <N>`, `--all`, `--json`.

## Examples

### Gather ranked context for a bug or feature

```sh
bykit context 'fix parseCommand token expiry' src
```

Example output:

```text
src/parser.ts (decl, ident)
  imports: src/tokens.ts
  imported by: src/cli.ts
  src/parser.ts:3-5  [parseCommand]
    3: export function parseCommand(input: string): Token {
    4-   return { kind: 'cmd', raw: input.trim() };
    5- }

src/cli.ts (ident, usage)
  imports: src/parser.ts
  src/cli.ts:1-2
    1: import { parseCommand } from './parser';
    2- 
  src/cli.ts:3-6  [runCli]
    3- export function runCli(line: string) {
    4:   const tok = parseCommand(line);
    5-   return tok.raw;
    6- }
```

### Scope with paths and globs

```sh
bykit context 'auth middleware' src --glob '!*.test.*'
bykit context 'config loader' src/config.rs src/main.rs
```

### Bound output with an approximate token estimate

```sh
bykit context 'rate limiter quota' src --max-tokens 600
bykit context 'rate limiter quota' src --tokens --json
```

When `--tokens` or `--max-tokens` is set:
- Plain output prefixes a summary line such as `3 of 9 files · ~410/600 est. tokens (approx)`.
- JSON output includes a `tokenEstimate` object (when budget allows):
  ```json
  {
    "approxTokens": 410,
    "maxTokens": 600,
    "approximate": true,
    "method": "heuristic"
  }
  ```

### Paging, `--all`, and `--json`

```sh
bykit context 'session timeout' --budget 1200 --page 2
bykit context 'session timeout' src --all --json
```

`--json` follows Bykit's standard envelope (`output`, `page`, `pages`, `truncatedChars`, `total`, plus `partial` when a scan stops early or skips unreadable/large files) and attaches structured `files` metadata when it fits comfortably inside the budget (or always under `--all`).

## How Ranking Works

1. **Query extraction**: Extracts exact identifiers (including `camelCase`, `PascalCase`, `snake_case`, `kebab-case`, qualified `Owner::member`/`Owner.member`, and backticked tokens), splits compound identifiers into sub-tokens, extracts explicit path hints (such as `src/auth.rs`), and filters common English stop-words when stronger terms exist.
2. **Scoped walk**: Reuses Bykit's walker (`ignore`), honoring `.gitignore` / `.ignore`, skipping `.git`, and skipping binary files (NUL bytes or invalid UTF-8/UTF-16).
3. **Multi-signal scoring** (deterministic integer math):
   - Exact symbol declarations (via Bykit's multi-language outline/declaration scanner) rank highest.
   - Declaration names matching task terms and explicit path/filename matches rank above plain usages.
   - Code usages rank above comment-only mentions.
   - Rare terms (lower document frequency across matching files) weigh more than common terms, and files covering more distinct task terms receive a coverage bonus.
   - Test files are mildly dampened unless the task mentions tests, specs, mocks, or fixtures.
   - Ties break deterministically by exact declarations, term coverage, and normalized display path.
4. **Compact local snippets**: Groups hits by enclosing declaration (showing short declarations whole and longer declarations as signature header + local windows around top hits) and formats explicit `path:line` / `path:start-end` locations.
5. **Local dependencies**: For top-ranked files (unless `--no-deps` is passed), parses direct local imports and in-scope importers for JS/TS (including `tsconfig.json`/`jsconfig.json` path aliases), Rust, Python, Go, and C/C++ quoted includes. Only files that actually exist inside the walked scope are reported.

## Limitations

- **Approximate token estimates**: `--tokens` and `--max-tokens` use a fast local heuristic (`~5` ASCII identifier chars/token, `~3` ASCII punctuation chars/token, `1` token/newline, conservative `1–2` tokens for non-ASCII Unicode chars). It is intentionally local and offline — not exact for any specific model's BPE tokenizer (cl100k, o200k, SentencePiece, etc.).
- **Lexical, not semantic/LSP**: Ranking uses lexical signals, identifier splitting, and Bykit's syntax-based declaration scanner rather than embeddings or compiler type resolution. Synonyms that do not share words or identifiers with the codebase will not match.
- **Dependency discovery scope & languages**: Related `imports` / `imported by` are resolved only for JS/TS, Rust, Python, Go, and C/C++ local `#include "..."`, and strictly within the walked path scope (so scoping to a single file will not list outside neighbors, and external packages or dynamic runtime paths are omitted rather than guessed).
- **Resource bounds**:
  - Files larger than `1 MiB` are skipped (noted in `partial` / `skippedLargeFiles`) to avoid large allocations.
  - Binary and non-UTF-8/non-BOM-UTF-16 files are skipped silently.
  - Queries are bounded to 32 distinct terms and 16 exact identifiers, `--max-files` to `200`, and `--max-tokens` to `100,000`.
  - Without `--all`, both file scanning and incoming-importer dependency discovery share Bykit's standard scan deadline (stopping deterministically on 64-file batch boundaries, skipping full importer rescans after a partial scan, and marking output as `partial`).
  - Even on zero-match queries, echoed query previews are capped and `--max-tokens` strictly bounds the empty-result text.
