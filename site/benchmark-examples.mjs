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
