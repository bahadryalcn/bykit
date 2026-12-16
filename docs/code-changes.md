# Code changes: `diff --semantic` and `read --changes`

Two ways to see what changed in code without reading it all again.

- `bykit diff --semantic` reports which declarations Git's changes add, remove or edit.
- `bykit read FILE --changes` shows a file once, then on later reads only the lines that
  changed since the read before.

## `bykit diff --semantic`

```
bykit diff --semantic                      # HEAD against the working tree
bykit diff --semantic --staged             # HEAD against the index
bykit diff --semantic --base main          # merge base of main and HEAD against the working tree
bykit diff --semantic --base main --staged # ... against the index
bykit diff --semantic main..topic          # a range: A..B or A...B
bykit diff --semantic src tests            # only these paths (also after a range)
```

The files and both sides of each come from one `git diff --raw --numstat`, the same list that
`bykit diff` prints. Paths, `--staged`, `--base REV` and ranges mean what they mean there.
Before the first commit, the working tree is compared with the empty tree.

Example:

```
2 changed files · 1 added, 1 removed, 1 signature, 1 edited · 1 not compared
img.bin  binary, not compared
src/lib.rs +3 -3
  * 5-7: fn edit()
  ~ 9: fn sign(a: u16)
      was: fn sign(a: u8)
  + 12: fn fresh()
  - (was 12) fn gone()
  other lines: +1 -0 outside declarations
untracked: 1 (not compared; `git add -N FILE` includes one)
```

Each file starts with its path (`old -> new` for a rename), its status letter unless it is
`M`, and the lines added and removed. Below it:

| Mark | Meaning | Line number |
| --- | --- | --- |
| `+` | declaration added | now |
| `-` | declaration removed | before, `(was N)` |
| `~` | the line that names it changed (its signature line); `was:` shows the old one | now |
| `*` | lines inside its block changed, its signature line did not | its block now |
| `other lines` | changed non-blank lines outside every declaration | |

A member shows its qualified name in brackets when its line does not, such as
`fn start(&self)  [Server.start]`. A change inside a member is told for that member only,
not again for the type or `impl` around it.

Files that are not compared say why: `binary`, `too large`, `symbolic link`, `submodule`,
`conflicted` or `unreadable`. A file type without declaration rules shows
`no declaration rules for this file type: line counts only`. Untracked files are counted,
not compared, as `git diff` does not list them; `git add -N FILE` makes one part of the diff.

`--semantic` cannot be combined with `--file`, `--conflicts`, `--status`, `--tree` or `--name-only`, and
a range cannot be combined with `--staged` or `--base`. These exit with code 2.

### What it can and cannot tell

It is the outline (`bykit read FILE --outline`) of both sides plus a line diff. It does not
parse or type-check code. In particular:

- The languages are the ones `--outline` and `--symbol` have rules for: Rust, Go (top level),
  Java (types), JavaScript/TypeScript and their JSX forms, Python, C#, Kotlin, Swift, SQL and
  CSS/SCSS. Everything else is `line counts only`.
- Declarations are paired by qualified name; several with the same name (overloads, or
  redefinitions in Python) are paired in order. A renamed declaration is one removed and one
  added. A moved declaration with the same text is no change.
- "Signature" means the one line that names the declaration, compared without differences in
  whitespace. A parameter on another line of a multi-line signature counts as an edit (`*`).
- Comments and attributes that the outline puts in a declaration's block count as edits of it.
- Git's own rename detection pairs renamed files; text filters such as LFS or `textconv` are
  not applied, and line endings are compared as LF.

### Limits

At most 200 files are compared; the rest are listed with their line counts (give paths to
narrow). A side larger than 2 MiB is `too large`. At most 40 declarations are listed per
file, then `… N more declarations`. The line diff of one file stops refining after 2 seconds
and then reports a coarser, still correct, set of changed lines.

## `bykit read FILE --changes`

```
bykit read src/app.ts --changes                       # first time: the whole file
bykit read src/app.ts --changes                       # later: only what changed
bykit read src/app.ts --changes --changes-scope agent2   # a baseline of its own
bykit read src/app.ts --changes --changes-reset       # start again: the whole file
```

The first `--changes` read of a file prints every line, numbered, after a line such as
`src/app.ts: baseline saved, 120 lines; the next --changes read shows only changed lines`.
Each later one compares the file with the read before and prints only the changed hunks:

```
src/app.ts: read 3, 2 changed hunks since the read before (4 min ago) · +3 -2 · 121 lines now
@@ 10-11 changed (was 10)
10: const limit = 20;
11: const retry = 3;
@@ 2 lines removed (was 40-41), now after line 39
@@ 90 added
90: export { limit };
```

Line numbers are those of the file now; `was` gives the lines before. Removed lines are not
shown, as their text was never kept. Without changes the answer is `no changes`.

A plain `bykit read` never reads or writes this state; only `--changes` does.

### Scope

A baseline belongs to one file (its canonical path) and one scope. The scope is `default`
unless `--changes-scope NAME` names another (1-64 letters, digits, `.`, `_` or `-`). Use a
scope per agent or task when several read the same file, so that one does not advance the
baseline of another. `--changes-reset` replaces the baseline with the file as it is now.

### Pages

`--page N` shows a page of the answer that the last `--changes` read gave and never changes
the baseline, so a long answer can be paged through. If the file changed since that read,
`--page` fails and asks for a read without it. Before the first `--changes` read of a file,
`--page` fails too. `--changes-reset` cannot be combined with `--page`. `--all` prints the
whole answer at once.

### What is kept

The state is one small JSON file per file and scope in bykit's state folder
(`%LOCALAPPDATA%\bykit\read-changes` on Windows; `$XDG_STATE_HOME/bykit/read-changes`, else
`~/.local/state/bykit/read-changes` on other systems), next to an empty lock file. It holds:

- a 64-bit SipHash-2-4 digest of each line, keyed with a random key made for that baseline,
- a digest of the whole text and its length, the line count implied by the digests,
- the digests of the read before (for `--page`), a read counter and the time of the last read.

It never holds the text, the path or the scope: the file name is a digest of the scope and
the path. Someone who can read the state folder and guesses the exact text of a line can
confirm the guess with the key stored next to the digests, so treat that folder like the rest
of your user profile. Baselines that no call touched for 30 days are removed when a new one
is made.

### Safety

- A lock serializes calls for the same file and scope (another call waits up to 10 seconds).
- The new state is written to a temporary file and renamed over the old one only after the
  file was read and decoded, so a failed read (missing file, invalid text, too large) leaves
  the baseline as it was.
- A state file that cannot be read or does not fit together is never trusted: the read prints
  the whole file again and says that the previous baseline was replaced.

### Limits and flags

`--changes` reads one regular file of at most 8 MiB and 200,000 lines; it refuses a directory,
a device, a FIFO, several files and `FILE:A-B`. It cannot be combined with `--rev`, `--lines`,
`--start`, `--end`, `--tag`, `--symbol`, `--at`, `--outline`, `--match`, `--around` or
`--no-line-numbers`. `--chars N` clips long lines as for other reads. Line endings (CRLF or
LF) and a BOM are ignored when lines are compared.
