export const usualSuite = "Usual tools";
const rtkSuite = "Agent tools";
export const examples = [
  ["search", "Search", "Search a repo: every useTranslation (1600 hits in 800 files)", "Find 1,600 matches in 800 files", usualSuite],
  ["symbol", "Method", "Read one method (Engine.method85, 30 lines) of that file", "Read one complete method", usualSuite],
  ["edit", "Rename", "Rename useTranslation → useT across 4,000 files (800 change)", "Replace text in 800 of 4,000 files", usualSuite],
  ["tables", "Table counts", "SQLite: tables with row counts", "Count rows in each SQLite table", usualSuite],
  ["json", "JSON", "Read scripts from package.json", "Extract the package scripts", usualSuite],
  ["sql", "SQLite", "SQLite: latest 8 sessions (200,000 rows)", "Read the latest eight sessions", usualSuite],
  ["small", "Small repo", "Search a repo: every useTranslation (80 hits in 40 files)", "Find 80 matches in 40 files", usualSuite, "small"],
  ["local-counts", "Windows counts", "Change counts (60 files)", "Compare changes across 60 files", usualSuite],
  ["local-patch", "Windows patch", "Unified patch (one changed file)", "Review one complete patch", usualSuite],
  ["local-paths", "Windows paths", "Changed paths (60 files)", "List changed paths only", rtkSuite],
  ["diff", "Ubuntu counts", "Change counts (60 files)", "Compare changes across 60 files", "tokf", "large", "linux"],
  ["patch", "Ubuntu patch", "Unified patch (one changed file)", "Review one complete patch", "tokf", "large", "linux"],
  ["paths", "Ubuntu paths", "Changed paths (60 files)", "List changed paths only", "tokf", "large", "linux"],
  ["rtk", "RTK search", "Search: every useTranslation (1600 hits in 800 files)", "Check full search results against RTK", rtkSuite],
  ["bgrep", "bgrep", "Matching lines (literal)", "Bykit, ripgrep and bgrep", "bgrep"],
  ["logs", "Test log", "Generic test log (5,000 tests, 3 failures)", "Full test log and failure summary", "Log summary"],
  ["browser", "Screenshots", "Screenshot one element: 2 themes × 2 widths (4 PNGs)", "Capture four screenshots", "Agent tools", "single"],
  ["playwright", "Network", "Trace successful and failed requests", "Trace browser requests", "Playwright CLI", "single"],
  ["port", "Port", "Who is listening on a busy port?", "Identify a listener", "Usual tools", "single"],
  ["mac-search", "macOS search", "Matching lines (literal)", "Compare full search results on macOS", "bgrep", "large", "macos"],
].map(([id, label, workload, title, suite = usualSuite, scale = "large", platform = "windows"]) =>
  ({ id, label, workload, title, suite, scale, platform }));

// Shared by the HTML tables and the interactive explorer.
export const platformLabels = { windows: "Windows Server 2025", macos: "macOS (Apple silicon)", linux: "Linux (Ubuntu)" };
// Canonical suite order when the same verified comparison appears in more than one suite.
// Independent of measured tokens, latency, CPU time, or memory.
export const suitePriority = [
  usualSuite,
  "Agent tools",
  "bgrep",
  "Specialized CLI tools",
  "Playwright CLI",
  "tokf",
];

export function suiteRank(suite) {
  const index = suitePriority.indexOf(suite);
  return index === -1 ? suitePriority.length : index;
}

function compareSuites(left, right) {
  const rankDiff = suiteRank(left) - suiteRank(right);
  return rankDiff !== 0 ? rankDiff : left < right ? -1 : left > right ? 1 : 0;
}

export function pairKey(base, rival) {
  // Both suites run the same unwrapped rg command and check the same hits.
  let { workload } = base;
  let { variant } = rival;
  if (base.suite === "Agent tools" && base.outputScope === "Search results" &&
      base.variant === "bykit find --all" && rival.tool === "rg" &&
      variant === "rg -n (no wrapper)" && workload.startsWith("Search: every ")) {
    workload = workload.replace(/^Search: every /, "Search a repo: every ");
    variant = "rg -n";
  }
  return JSON.stringify([
    base.platform ?? null,
    base.scale,
    workload,
    base.outputScope,
    base.variant,
    rival.tool,
    variant,
  ]);
}

export function buildMatchedPairs(rows) {
  const groups = new Map();
  for (const row of rows) {
    if (!row.eligible || row.status !== "complete") continue;
    const key = JSON.stringify([row.platform ?? null, row.suite, row.workload, row.scale, row.outputScope]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
  const selected = new Map();
  for (const groupRows of groups.values()) {
    const base = groupRows.find(row => row.baseline && row.tool === "bykit");
    if (!base) continue;
    for (const rival of groupRows) {
      if (rival.tool === "bykit") continue;
      const key = pairKey(base, rival);
      const existing = selected.get(key);
      if (!existing || compareSuites(base.suite, existing.base.suite) < 0) {
        selected.set(key, { base, rival });
      }
    }
  }
  return [...selected.values()];
}
const percent = new Intl.NumberFormat("en", { maximumFractionDigits: 2 });
const statusLabels = {
  complete: "Check passed",
  partial: "Partial",
  failed: "Failed",
  unavailable: "Unavailable",
  reported: "Reported",
};

export function validNumber(value) {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

export function matched(rows, metric) {
  const passing = rows.filter(row => row.eligible && (!metric || validNumber(row[metric])));
  if (new Set(passing.map(row => row.tool)).size < 2 || new Set(passing.map(row => row.outputScope)).size !== 1) return [];
  return passing;
}

export function resultLabel(row) {
  if (row.eligible) return "Matched";
  if (row.validation && row.status === "failed") return "Check failed";
  return row.status === "complete" ? "Reference" : statusLabels[row.status] ?? "Unavailable";
}

export function outputLabel(row) {
  return row.validation && row.status === "failed"
    ? `Expected ${row.outputScope.toLowerCase()}` : row.outputScope;
}

export function exampleRows(data, example) {
  return data.rows.filter(row => row.platform === example.platform && row.suite === example.suite
    && row.workload === example.workload && row.scale === example.scale);
}

export function explainExample(example, rows) {
  const comparable = matched(rows);
  const search = example.id === "bgrep";
  const summary = example.id === "logs";
  const rawLog = rows.find(row => row.tool === "raw");
  const shortLog = rows.find(row => row.tool === "bykit");
  const message = summary && rawLog?.tokens && shortLog?.tokens && rows.every(r => r.status === "complete")
    ? `The summary used ${percent.format(100 * (1 - shortLog.tokens / rawLog.tokens))}% fewer tokens on this synthetic log. The full log stays on disk. These outputs differ and are excluded from rankings.`
    : search ? "All three tools search the same project. Only complete results enter the chart."
    : example.id === "edit" ? "Both Bykit modes check for concurrent edits, flush writes and keep rollback copies. The default lists ten files and --quiet prints totals. Python writes in place or flushes a temporary file before replacing each file. Neither script provides batch rollback or a report."
    : example.id === "symbol" ? "Bykit locates the declaration by name. The Python script reads a fixed 30-line window. Use --no-line-numbers for plain source."
    : ["local-counts", "diff"].includes(example.id) ? "The fixture has unstaged edits only. Bykit also checks for conflicts and untracked files. Git compares the index and working tree."
    : ["local-patch", "patch"].includes(example.id) ? "Bykit checks for staged changes too. Git returns the unstaged patch directly."
    : ["local-paths", "paths"].includes(example.id) ? "Each tool lists only tracked, unstaged paths. No line counts or patches are requested."
    : example.id === "search" || example.id === "small" ? "Bykit groups matches under each path. Ripgrep prints the path for every hit. See bgrep for the stricter full-line check."
    : example.id === "tables" ? "The SQLite CLI uses two calls to list tables and count their rows. Bykit uses one."
    : comparable.length
    ? "Lower values are better. Only commands that passed the same check enter the chart."
    : "No ranking. The checks do not establish equivalent results.";
  return [comparable[0]?.check ?? rows[0].check, message].join(" ");
}
