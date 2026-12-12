# Diagnose saved test and build logs

Run diagnose from the checkout that produced the log, or supply that folder with
`--root`. The `LOG` argument is a regular file and resolves from the current
directory. Relative source paths inside the log resolve from `--root`,
which defaults to the current directory.

~~~sh
bykit diagnose test.log
bykit diagnose logs/build.log --root packages/web
bykit diagnose logs/build.log --root packages/web --page 2 --json
bykit diagnose test.log --all
~~~

The report pairs a logged failure or stack frame with its file, line and
column when available. It shows up to two source lines on each side and marks
the reported line with `>`. Supported forms include Rust compiler spans and
test panics, Python tracebacks and pytest locations, TypeScript compiler
diagnostics, and JavaScript stack frames and `path:line:column` diagnostics.
Repeated locations and repeated unlocated messages are folded. The parser
reports a failure message without a source location when the log only provides
the message. A missing file or unavailable line still has its location hint.

Diagnose reads source in the selected checkout as it exists now. Use the same
revision and working directory as the original command for the best match.
Diagnose uses the locations recorded by the tool and has no source-map
resolution or root-cause inference. Native absolute paths must name files
under the canonical root with matching root spelling. Windows drive paths
from another machine still display as hints. Backslashes in logged relative
paths are accepted. Local `file:///` paths are supported when unescaped.

Excerpts are limited to UTF-8 Rust, Python and JS/TS source and Vue, Svelte
and Astro files. Hidden and credential-like paths, protected paths,
traversal, symbolic and hard links, Windows reparse points, and special files
cannot supply excerpts. A source file with a private-key block in its scanned
text is also skipped. Failure messages and excerpts can still include
sensitive text from the input or source.

Diagnose scans the first 8 MiB of the log and skips log lines
larger than 16 KiB. It retains up to 24 distinct locations and eight
unlocated messages, with at most six frames from a single failure section.
Each source file contributes up to 512 KiB of input and each displayed
source line is capped at 180 characters. The report marks a limited scan
as partial. Use `--all` to show the whole retained report, or `--budget`
and `--page` for smaller pages. `--json` uses the standard `output`,
`page`, `pages`, `truncatedChars` and `total` fields, with `partial` set when
diagnostics were limited. A successful report exits with status 0 even
when the supplied log contains failures or no diagnostics.
