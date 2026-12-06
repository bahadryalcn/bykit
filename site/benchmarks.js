const integer = new Intl.NumberFormat("en");
const decimal = new Intl.NumberFormat("en", { maximumFractionDigits: 2 });
const oneDecimal = new Intl.NumberFormat("en", { maximumFractionDigits: 1 });
const platformLabels = { windows: "Windows 11", macos: "macOS (Apple M5 Pro)", linux: "Linux (Debian, Docker on WSL2)" };

function rowPlatform(row) {
  if (row.platform) return row.platform;
  return row.suite.includes("WSL2") || row.suite.includes("Linux") ? "linux"
    : row.suite.includes("macOS") ? "macos" : "windows";
}

const featureTool = document.querySelector("#feature-tool");
const featureMatrix = document.querySelector("#feature-matrix");

function selectFeatureTool() {
  for (const row of featureMatrix.rows) {
    for (const [index, cell] of Array.from(row.cells).entries()) {
      cell.classList.toggle("selected-feature-tool", index === featureTool.selectedIndex + 2);
    }
  }
}

selectFeatureTool();
featureMatrix.classList.add("has-feature-selection");
featureTool.closest(".feature-picker").hidden = false;
featureTool.addEventListener("change", selectFeatureTool);

// Three significant figures at most, so values read at a glance: 9.8 ms, 21.4 ms, 145 ms, 1.27 s.
function shortTime(ms) {
  if (ms >= 1000) return `${decimal.format(ms / 1000)} s`;
  if (ms >= 100) return `${integer.format(Math.round(ms))} ms`;
  return `${oneDecimal.format(ms)} ms`;
}

const metricLabels = {
  tokens: { unit: "tokens", format: (value) => integer.format(value) },
  medianMs: { unit: "milliseconds", format: shortTime },
  p90Ms: { unit: "milliseconds", format: shortTime },
  cpuMs: { unit: "milliseconds of CPU time (all processes the call started)", format: shortTime },
  peakMb: { unit: "megabytes of peak memory (largest process)", format: (value) => `${oneDecimal.format(value)} MB` },
  coverage: { format: (value) => `${decimal.format(value)}%` },
};
const statusLabels = {
  complete: "Complete",
  partial: "Partial",
  failed: "Failed",
  unavailable: "Unavailable",
  reported: "Reported",
};
const scaleLabels = { small: "Small", large: "Large", single: "Fixed size" };

// Plain-language comparison of Bykit with another tool on one metric.
// ratio = other tool / Bykit, so above 1 means Bykit used less.
const metricWords = {
  tokens: { better: "fewer tokens", worse: "more tokens", times: "as many tokens", noun: "tokens" },
  medianMs: { better: "less time", worse: "more time", times: "as long", noun: "time" },
  p90Ms: { better: "less time", worse: "more time", times: "as long", noun: "time" },
  cpuMs: { better: "less CPU", worse: "more CPU", times: "the CPU", noun: "CPU" },
  peakMb: { better: "less memory", worse: "more memory", times: "the memory", noun: "memory" },
};

function gapLevel(ratio) {
  const distance = Math.abs(Math.log2(ratio));
  if (distance < Math.log2(1.04)) return 0;
  if (distance < Math.log2(1.4)) return 1;
  if (distance < 1) return 2;
  if (distance < 2) return 3;
  return 4;
}

function verdictFromRatio(ratio, metric) {
  const words = metricWords[metric];
  const level = gapLevel(ratio);
  if (level === 0) return { text: "About the same", tone: "same", level };
  if (ratio > 1) {
    const saved = (1 - 1 / ratio) * 100;
    return { text: `${saved >= 99.5 ? oneDecimal.format(saved) : Math.round(saved)}% ${words.better}`, tone: "good", level };
  }
  const extra = 1 / ratio - 1;
  const text = extra < 0.95 ? `${Math.round(extra * 100)}% ${words.worse}` : `${oneDecimal.format(1 / ratio)} times ${words.times}`;
  return { text, tone: "worse", level };
}

function verdict(bykitValue, otherValue, metric) {
  if (!validNumber(bykitValue) || !validNumber(otherValue) || bykitValue <= 0 || otherValue <= 0) return null;
  return verdictFromRatio(otherValue / bykitValue, metric);
}

function listWords(words) {
  return words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}
const pageSize = 25;
const examples = [
  {
    id: "logs",
    label: "Diagnose failures",
    workload: "Generic test output, not a known runner (5,000 lines, 3 different failures)",
    suite: "Agent tools",
    scale: "large",
    variants: ["bykit run --", "raw output", "rtk test", "rtk err"],
    title: "Find three failures in 5,000 lines",
    check: "every expected failure fact",
    takeaway: "Bykit kept every expected fact in 760 tokens instead of 108,044. The raw command finished first and used the least CPU time; peak memory was the same for all four. The two RTK filters shown retained fewer of the expected facts on this fixture.",
  },
  {
    id: "symbol",
    label: "Read one method",
    workload: "Read one complete TypeScript method by name",
    suite: "Specialized CLI tools",
    scale: "small",
    variants: ["bykit read --symbol", "ast-grep scan"],
    title: "Read a complete TypeScript method",
    check: "the complete method",
    takeaway: "Both commands returned the full method with the same peak memory. Bykit used 70% fewer tokens, finished sooner and used less CPU time. ast-grep also supports structural patterns and rewrites.",
  },
  {
    id: "edit",
    label: "Apply eight edits",
    workload: "Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)",
    suite: "Usual tools",
    scale: "single",
    title: "Check eight edits byte for byte",
    check: "byte-identical edits",
    takeaway: "Both Bykit modes matched the expected bytes for all eight edits in about 100 ms of CPU time and 1.3 MB of memory. The Python heredoc used 258 ms and 5.9 MB, the Node script 373 ms and 19 MB, and both matched seven edits, as did the edit simulator. The simulator runs inside the agent, so it has no runtime, CPU or memory figures.",
  },
  {
    id: "json",
    label: "Read package scripts",
    workload: "Read scripts from package.json",
    suite: "Usual tools",
    scale: "large",
    variants: ["bykit json", "jq", "cat"],
    title: "Extract just the package scripts",
    check: "the expected scripts",
    takeaway: "Bykit and jq returned the same 65 tokens at about the same speed, CPU time and memory. cat also contained the answer, along with the rest of the file.",
  },
  {
    id: "browser",
    label: "Capture four PNGs",
    workload: "Screenshot one element: 2 themes × 2 widths (4 PNGs)",
    suite: "Agent tools",
    scale: "single",
    title: "Capture two themes at two widths",
    check: "four valid PNGs",
    takeaway: "All three used the same local browser and produced four valid PNGs. Bykit ran one call with fewer tokens, less CPU time and a lower browser memory peak. The agent-browser figures include its background browser daemon.",
  },
  {
    id: "playwright",
    label: "Trace requests",
    workload: "Trace successful and failed requests",
    suite: "Playwright CLI",
    scale: "single",
    title: "Find successful and failed browser requests",
    check: "the expected requests",
    takeaway: "Both commands recovered the expected request evidence. Bykit needed one call instead of four: about 2.8× faster, with 29% less CPU time and a lower memory peak. The Playwright CLI figures include its background browser daemon.",
  },
  {
    id: "diff",
    label: "Review changed files",
    workload: "What changed? (60 modified files)",
    suite: "tokf",
    platform: "linux",
    scale: "large",
    title: "Identify 60 changed files",
    check: "all 60 changed files",
    takeaway: "All four named the changed files. git diff --stat used the fewest tokens, CPU time and memory and finished first. tokf wraps that same command, so its tokens match; RTK ran a full diff, which also includes line-level changes.",
  },
  {
    id: "port",
    label: "Find a listener",
    workload: "Who is listening on a busy port?",
    suite: "Usual tools",
    scale: "single",
    title: "Find the process listening on Windows",
    check: "the listening process",
    takeaway: "Bykit, PowerShell and Windows netstat each found the process. PowerShell's startup made it the slowest and largest: about 1.3 s and 103 MB, against 33 ms and 2.4 MB for Bykit. lsof is not available on Windows.",
  },
];

const explorer = document.querySelector("#benchmark-explorer");
const loadMessage = document.querySelector("#load-message");
const filters = {
  tool: document.querySelector("#tool-filter"),
  workload: document.querySelector("#workload-filter"),
  scale: document.querySelector("#scale-filter"),
  status: document.querySelector("#status-filter"),
  sort: document.querySelector("#sort-results"),
};
const chartWorkload = document.querySelector("#chart-workload");
const chartMetric = document.querySelector("#chart-metric");
const chartBars = document.querySelector("#comparison-bars");
const chartEmpty = document.querySelector("#comparison-empty");
const chartScenario = document.querySelector("#comparison-scenario");
const chartUnit = document.querySelector("#comparison-unit");
const tableWrapper = document.querySelector("#matrix-scroll");
const compareTable = document.querySelector("#compare-table");
const compareBody = document.querySelector("#compare-rows");
const rawTable = document.querySelector("#raw-table");
const tableBody = document.querySelector("#result-rows");
const viewCompareBtn = document.querySelector("#view-compare");
const viewRawBtn = document.querySelector("#view-raw");
const platformShort = { windows: "Windows", macos: "macOS", linux: "Linux" };
const matrixEmpty = document.querySelector("#matrix-empty");
const resultsCount = document.querySelector("#results-count");
const pagination = document.querySelector("#result-pagination");
const previousPage = document.querySelector("#previous-page");
const nextPage = document.querySelector("#next-page");
const pageNumber = document.querySelector("#page-number");

function validNumber(value) {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function metricValue(value, metric) {
  return validNumber(value) ? metricLabels[metric].format(value) : "—";
}

function element(tag, text, className) {
  const output = document.createElement(tag);
  if (text) output.textContent = text;
  if (className) output.className = className;
  return output;
}

function withDetail(tag, label, detail, className) {
  const output = element(tag, label, className);
  if (detail) output.append(element("small", detail));
  return output;
}

function option(label, value) {
  return new Option(label, value);
}

function workloadKey(row) {
  return JSON.stringify([rowPlatform(row), row.suite, row.workload]);
}

function sameRunKey(row) {
  return JSON.stringify([rowPlatform(row), row.suite, row.workload, row.scale]);
}

function groupBy(rows, key) {
  const groups = new Map();
  for (const row of rows) {
    const name = key(row);
    if (!groups.has(name)) groups.set(name, []);
    groups.get(name).push(row);
  }
  return groups;
}

const suitePriority = new Map([
  ["Agent tools", 0],
  ["Playwright CLI", 1],
  ["Specialized CLI tools", 2],
  ["tokf", 3],
  ["Usual tools", 4],
]);
const platformPriority = { windows: 0, macos: 10, linux: 20 };

function sortByMetric(rows, key) {
  const ordered = [...rows];
  if (key === "workload") {
    const byGroup = groupBy(ordered, sameRunKey);
    const groupRank = (groupRows) => {
      const hasComparableTokens = groupRows.some((r) => r.tool === "bykit" && r.status === "complete" && validNumber(r.tokens))
        && groupRows.some((r) => r.tool !== "bykit" && validNumber(r.tokens));
      const allReported = groupRows.every((r) => r.status === "reported");
      const tier = allReported ? 2 : hasComparableTokens ? 0 : 1;
      const suite = (suitePriority.get(groupRows[0].suite) ?? 9) + (platformPriority[rowPlatform(groupRows[0])] ?? 30);
      return tier * 100 + suite;
    };
    const sortedGroups = [...byGroup.values()].sort((a, b) => groupRank(a) - groupRank(b));
    const statusRank = (r) => (r.status === "complete" ? 0 : r.status === "partial" ? 1 : 2);
    return sortedGroups.flatMap((groupRows) => [
      ...groupRows.filter((r) => r.tool === "bykit").sort((a, b) => statusRank(a) - statusRank(b)),
      ...groupRows.filter((r) => r.tool !== "bykit").sort((a, b) => statusRank(a) - statusRank(b)),
    ]);
  }
  const direction = key === "coverage" ? -1 : 1;
  return ordered.sort((left, right) => {
    const leftValue = left[key];
    const rightValue = right[key];
    if (!validNumber(leftValue)) return validNumber(rightValue) ? 1 : 0;
    if (!validNumber(rightValue)) return -1;
    return direction * (leftValue - rightValue);
  });
}

function showRunMetadata(data) {
  const measured = new Date(data.measuredAt ?? "");
  const date = Number.isNaN(measured.getTime()) ? "—" : new Intl.DateTimeFormat("en-GB", {
    dateStyle: "long", timeZone: "UTC",
  }).format(measured);
  document.querySelector("#run-rows").textContent = integer.format(data.rows.length);
  document.querySelector("#run-tools").textContent = integer.format(data.tools.length);
  document.querySelector("#run-date").textContent = date;
  document.querySelector("#run-metadata").hidden = false;
}

function makeMeter(value, metric, maximum) {
  const meter = document.createElement("progress");
  meter.max = maximum;
  meter.value = value;
  meter.setAttribute("aria-hidden", "true");
  return meter;
}

function renderExamples(data, applyFilters, toolLabel) {
  const runChoices = document.querySelector("#example-choices");
  const toolGrid = document.querySelector("#example-tools");
  const title = document.querySelector("#example-title");
  const context = document.querySelector("#example-context");
  const takeaway = document.querySelector("#example-takeaway");
  const matrixLink = document.querySelector("#example-matrix");
  const casesById = new Map(examples.map((example) => [example.id, example]));
  let activeExample;

  function renderMetric(row, metric, label, maximum) {
    const item = element("div", null, "example-metric");
    item.append(element("dt", label), element("dd", metricValue(row[metric], metric)));
    if (validNumber(row[metric])) item.lastElementChild.append(makeMeter(row[metric], metric, maximum));
    return item;
  }

  function renderExample(example) {
    activeExample = example;
    for (const button of runChoices.children) {
      button.setAttribute("aria-pressed", String(button.dataset.example === example.id));
    }
    const platform = example.platform ?? "windows";
    const candidates = data.rows.filter((row) => rowPlatform(row) === platform && row.suite === example.suite
      && row.workload === example.workload && row.scale === example.scale);
    const rows = example.variants
      ? example.variants.flatMap((variant) => candidates.filter((row) => row.variant === variant))
      : candidates;
    title.textContent = example.title;
    context.textContent = `Measured on ${platformLabels[platform]}, checked for ${example.check}.`;
    if (rows.length === 0) {
      toolGrid.replaceChildren();
      takeaway.textContent = "This example is unavailable in the current data. Open the matrix for the rest of the results.";
      return;
    }
    takeaway.textContent = example.takeaway;
    const maxTokens = Math.max(1, ...rows.filter((row) => validNumber(row.tokens)).map((row) => row.tokens));
    const maxOf = (metric) => Math.max(1, ...rows.filter((row) => validNumber(row[metric])).map((row) => row[metric]));
    toolGrid.replaceChildren(...rows.map((row) => {
      const card = element("article", null, "example-tool");
      card.dataset.tool = row.tool;
      const name = element("h4", toolLabel(row.tool));
      if (row.variant) name.append(element("code", row.variant));
      const measures = element("dl", null, "example-measures");
      measures.append(renderMetric(row, "medianMs", "Median time", maxOf("medianMs")), renderMetric(row, "tokens", "Total tokens", maxTokens),
        renderMetric(row, "cpuMs", "CPU time", maxOf("cpuMs")), renderMetric(row, "peakMb", "Peak memory", maxOf("peakMb")));
      const proof = element("p", null, "example-proof");
      const status = element("span", statusLabels[row.status] ?? statusLabels.unavailable, "row-status");
      status.dataset.status = row.status;
      proof.append(status);
      if (row.coverageLabel) proof.append(element("span", row.coverageLabel));
      card.append(name, measures, proof);
      return card;
    }));
  }

  for (const example of examples) {
    const button = element("button", example.label, "surface-button");
    button.type = "button";
    button.dataset.example = example.id;
    button.setAttribute("aria-controls", "measured-case");
    button.addEventListener("click", () => renderExample(example));
    runChoices.append(button);
  }
  for (const link of document.querySelectorAll("a[data-example]")) {
    const example = casesById.get(link.dataset.example);
    if (example) link.addEventListener("click", () => renderExample(example));
  }
  matrixLink.addEventListener("click", () => {
    filters.tool.value = "";
    filters.status.value = "";
    filters.scale.value = activeExample.scale;
    filters.workload.value = workloadKey({ platform: "windows", ...activeExample });
    filters.sort.value = "workload";
    applyFilters();
  });
  renderExample(examples[0]);
  document.querySelector("#benchmark-examples").hidden = false;
}

function createDataExplorer(data) {
  const tools = new Map(data.tools.map((tool) => [tool.id, tool]));
  const toolLabel = (id) => tools.get(id)?.label ?? id;
  const scales = [...new Set(data.rows.map((row) => row.scale))];
  let matching = data.rows;
  let pairs = [];
  let groups = new Map();
  let currentPage = 1;
  let viewMode = "compare";
  let activePlatform = "";
  const platformButtons = [...document.querySelectorAll("[data-platform]")];

  function median(values) {
    if (!values.length) return null;
    const sorted = [...values].sort((a, b) => a - b);
    const mid = Math.floor(sorted.length / 2);
    return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  }

  function buildAllPairs(rows) {
    const out = [];
    for (const [, groupRows] of groupBy(rows, sameRunKey)) {
      const bykits = groupRows.filter((r) => r.tool === "bykit");
      if (!bykits.length) continue;
      const completeBykits = bykits.filter((r) => r.status === "complete");
      const base = (completeBykits.length ? completeBykits : bykits)
        .sort((a, b) => (a.tokens ?? Infinity) - (b.tokens ?? Infinity))[0];
      for (const rival of groupRows) {
        if (rival.tool === "bykit") continue;
        const tokSavePct = validNumber(base.tokens) && validNumber(rival.tokens) && rival.tokens > 0
          ? (1 - base.tokens / rival.tokens) * 100
          : null;
        const ratio = (metric) => validNumber(base[metric]) && validNumber(rival[metric]) && base[metric] > 0 && rival[metric] > 0
          ? rival[metric] / base[metric]
          : null;
        out.push({ base, rival, tokSavePct, tokRatio: ratio("tokens"), speedup: ratio("medianMs"), cpuRatio: ratio("cpuMs"), memRatio: ratio("peakMb") });
      }
    }
    return out;
  }

  // Bykit counts as ahead on a metric when it used less or the same; tokens allow 3% for tokenizer noise.
  const winMetrics = [
    { key: "tokRatio", metric: "tokens", label: "Fewer tokens", short: "Tokens", wins: (r) => r >= 1 / 1.03 },
    { key: "speedup", metric: "medianMs", label: "Faster", short: "Time", wins: (r) => r >= 1 },
    { key: "cpuRatio", metric: "cpuMs", label: "Less CPU time", short: "CPU", wins: (r) => r >= 1 },
    { key: "memRatio", metric: "peakMb", label: "Less memory", short: "Memory", wins: (r) => r >= 1 },
  ];

  function shares(pairList) {
    const result = {};
    for (const metric of winMetrics) {
      const measured = pairList.filter((p) => p[metric.key] !== null);
      const wins = measured.filter((p) => metric.wins(p[metric.key])).length;
      result[metric.key] = { share: measured.length ? wins / measured.length : null, wins, total: measured.length };
    }
    return result;
  }

  function selectTool(toolId) {
    filters.tool.value = filters.tool.value === toolId ? "" : toolId;
    applyFilters();
  }

  function verdictCell(result, label) {
    const cell = element("td", null, "verdict-cell");
    cell.dataset.label = label;
    if (!result) {
      cell.dataset.tone = "none";
      cell.append(element("span", "Not measured", "verdict-text"));
      return cell;
    }
    cell.dataset.tone = result.tone;
    cell.dataset.level = String(result.level);
    cell.append(element("span", result.text, "verdict-text"));
    return cell;
  }

  function renderShareTable(byPlatform) {
    const table = element("table", null, "share-table");
    table.append(element("caption", "Share of tasks where Bykit used less, by operating system", "sr-only"));
    const headRow = document.createElement("tr");
    headRow.append(element("th", "System"), ...winMetrics.map((metric) => element("th", metric.short)));
    for (const cell of headRow.children) cell.scope = "col";
    const head = document.createElement("thead");
    head.append(headRow);
    const body = document.createElement("tbody");
    for (const [id, list] of byPlatform) {
      const line = document.createElement("tr");
      const name = withDetail("th", platformShort[id], `${integer.format(list.length)} tasks`);
      name.scope = "row";
      line.append(name);
      const result = shares(list);
      for (const metric of winMetrics) {
        const { share, wins, total } = result[metric.key];
        const cell = element("td", null, "share-cell");
        if (share === null) {
          cell.append(element("span", "No data", "share-value is-empty"));
        } else {
          const track = element("span", null, "share-track");
          const fill = element("span", null, "share-fill");
          fill.style.inlineSize = `${Math.round(share * 100)}%`;
          track.append(fill);
          cell.append(element("span", `${Math.round(share * 100)}%`, "share-value"), track);
          cell.title = `${wins} of ${total} tasks`;
          if (share >= 0.5) cell.dataset.ahead = "true";
        }
        line.append(cell);
      }
      body.append(line);
    }
    table.append(head, body);
    document.querySelector("#share-table").replaceChildren(table);
  }

  function renderToolTable(completePairs) {
    const columns = winMetrics.map((metric) => ({ ...metric, header: { tokens: "Tokens", medianMs: "Time", cpuMs: "CPU time", peakMb: "Peak memory" }[metric.metric] }));
    const rows = [...groupBy(completePairs, (p) => p.rival.tool)].map(([toolId, list]) => {
      const results = columns.map((column) => {
        const ratio = median(list.map((p) => p[column.key]).filter((v) => v !== null));
        return ratio === null ? null : verdictFromRatio(ratio, column.metric);
      });
      return { toolId, label: toolLabel(toolId), count: list.length, results };
    }).sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));

    const table = element("table", null, "tool-table");
    table.append(element("caption", "Median result of Bykit against each tool", "sr-only"));
    const headRow = document.createElement("tr");
    headRow.append(element("th", "Compared with"), ...columns.map((column) => element("th", column.header)));
    for (const cell of headRow.children) cell.scope = "col";
    const head = document.createElement("thead");
    head.append(headRow);
    const body = document.createElement("tbody");
    for (const row of rows) {
      const ahead = [];
      const behind = [];
      row.results.forEach((result, index) => {
        if (result?.tone === "good") ahead.push(metricWords[columns[index].metric].noun);
        if (result?.tone === "worse") behind.push(metricWords[columns[index].metric].noun);
      });
      const summary = [
        `${integer.format(row.count)} ${row.count === 1 ? "task" : "tasks"}.`,
        ahead.length ? `Bykit ahead on ${listWords(ahead)}.` : "",
        behind.length ? `${row.label} ahead on ${listWords(behind)}.` : "",
      ].filter(Boolean).join(" ");
      const line = document.createElement("tr");
      const name = document.createElement("th");
      name.scope = "row";
      const button = element("button", null, "tool-pick");
      button.type = "button";
      button.dataset.overviewTool = row.toolId;
      button.setAttribute("aria-pressed", String(filters.tool.value === row.toolId));
      button.append(element("strong", row.label), element("small", summary));
      button.addEventListener("click", () => selectTool(row.toolId));
      name.append(button);
      line.append(name, ...row.results.map((result, index) => verdictCell(result, columns[index].header)));
      body.append(line);
    }
    table.append(head, body);
    document.querySelector("#tool-table").replaceChildren(table);
  }

  function renderOutcomes(completePairs) {
    const dots = completePairs.filter((p) => p.tokRatio !== null && p.speedup !== null);
    const boxes = [
      { kind: "best", label: "Faster and fewer tokens", test: (p) => p.speedup >= 1 && p.tokRatio >= 1 / 1.03 },
      { kind: "mixed", label: "Fewer tokens, but slower", test: (p) => p.speedup < 1 && p.tokRatio >= 1 / 1.03 },
      { kind: "mixed", label: "Faster, but more tokens", test: (p) => p.speedup >= 1 && p.tokRatio < 1 / 1.03 },
      { kind: "behind", label: "Slower and more tokens", test: (p) => p.speedup < 1 && p.tokRatio < 1 / 1.03 },
    ];
    document.querySelector("#outcome-grid").replaceChildren(...boxes.map((box) => {
      const matched = dots.filter(box.test);
      const tile = element("article", null, "outcome-tile");
      tile.dataset.kind = box.kind;
      const perSystem = [...groupBy(matched, (p) => rowPlatform(p.base))]
        .map(([id, list]) => `${platformShort[id]} ${integer.format(list.length)}`).join(", ");
      tile.append(
        element("h4", box.label),
        element("strong", integer.format(matched.length)),
        element("span", dots.length ? `${Math.round((matched.length / dots.length) * 100)}% of ${integer.format(dots.length)} tasks` : "No tasks"),
        element("small", perSystem || "None"),
      );
      return tile;
    }));
  }

  function renderOverview(scopeRows) {
    const completePairs = buildAllPairs(scopeRows).filter(
      (p) => p.base.status === "complete" && p.rival.status === "complete",
    );
    const medTokSave = median(completePairs.map((p) => p.tokSavePct).filter((v) => v !== null));
    document.querySelector("#rings-value").textContent = medTokSave !== null ? `${oneDecimal.format(Math.max(0, medTokSave))}%` : "No data";

    const overall = shares(completePairs);
    // The rings are optional: without bench-charts.js the legend still lists every share.
    if (typeof BenchCharts !== "undefined") BenchCharts.rings(
      document.querySelector("#ring-plot"),
      document.querySelector("#ring-legend"),
      winMetrics.map((metric) => ({
        label: metric.label,
        short: metric.short,
        share: overall[metric.key].share,
        detail: `${integer.format(overall[metric.key].wins)} of ${integer.format(overall[metric.key].total)} tasks`,
      })),
      { value: integer.format(completePairs.length), caption: "tasks" },
    );

    const byPlatform = groupBy(completePairs, (p) => rowPlatform(p.base));
    renderShareTable(Object.keys(platformLabels).filter((id) => byPlatform.has(id)).map((id) => [id, byPlatform.get(id)]));
    renderToolTable(completePairs);
    renderOutcomes(completePairs);
  }

  function syncOverviewSelection() {
    for (const btn of document.querySelectorAll("[data-overview-tool]")) {
      btn.setAttribute("aria-pressed", String(btn.dataset.overviewTool === filters.tool.value));
    }
  }

  const usedTools = new Set(data.rows.map((row) => row.tool));
  filters.tool.append(...[...usedTools].map((id) => option(toolLabel(id), id)));
  filters.scale.append(...scales.map((id) => option(scaleLabels[id] ?? id, id)));
  for (const [, suiteRows] of groupBy(data.rows, (row) => JSON.stringify([rowPlatform(row), row.suite]))) {
    const optgroup = document.createElement("optgroup");
    optgroup.label = `${platformLabels[rowPlatform(suiteRows[0])]}, ${suiteRows[0].suite}`;
    for (const [key, [row]] of groupBy(suiteRows, workloadKey)) optgroup.append(option(row.workload, key));
    filters.workload.append(optgroup);
  }

  function chartLabel(row) {
    return `${row.workload} (${(scaleLabels[row.scale] ?? row.scale).toLowerCase()}, ${platformLabels[rowPlatform(row)]})`;
  }

  function makeBar(row, metric, maximum) {
    const bar = element("div", null, "comparison-row");
    bar.dataset.tool = row.tool;
    bar.append(withDetail("span", toolLabel(row.tool), row.variant, "comparison-label"), makeMeter(row[metric], metric, maximum),
      element("span", metricValue(row[metric], metric), "comparison-value"));
    return bar;
  }

  function renderChart() {
    const metric = chartMetric.value;
    const candidates = groups.get(chartWorkload.value) ?? [];
    const status = candidates.some((row) => row.status === "complete") ? "complete" : "reported";
    const chartRows = sortByMetric(candidates.filter((row) => row.status === status && validNumber(row[metric])), metric);
    const maximum = Math.max(1, ...chartRows.map((row) => row[metric]));
    chartBars.replaceChildren(...chartRows.map((row) => makeBar(row, metric, maximum)));
    chartBars.hidden = chartRows.length === 0;
    chartScenario.hidden = chartRows.length === 0;
    chartScenario.textContent = candidates.length ? chartLabel(candidates[0]) : "";
    chartEmpty.hidden = chartRows.length > 0;
    chartEmpty.textContent = candidates.length === 0 ? "Choose filters with matching results."
      : "No comparable values for this metric. The result matrix shows the available measurements.";
    chartUnit.hidden = chartRows.length === 0;
    const scope = status === "reported" ? "Reported without a correctness check. " : "";
    chartUnit.textContent = `${scope}Bars start at zero and measure ${metricLabels[metric].unit}.`;
  }

  function showChartGroups() {
    const previous = chartWorkload.value;
    groups = groupBy(matching, sameRunKey);
    chartWorkload.replaceChildren(...[...groups].map(([key, [row]]) => option(chartLabel(row), key)));
    chartWorkload.disabled = groups.size === 0;
    chartMetric.disabled = groups.size === 0;
    if (groups.has(previous)) {
      chartWorkload.value = previous;
    } else {
      const groupEntries = [...groups];
      const comparable = groupEntries.find(([, rows]) => new Set(rows.filter((row) => row.status === "complete").map((row) => row.tool)).size > 1)
        ?? groupEntries.find(([, rows]) => rows.some((row) => ["complete", "reported"].includes(row.status) && validNumber(row[chartMetric.value])));
      if (comparable) chartWorkload.value = comparable[0];
    }
    renderChart();
  }

  const bykitBaselines = new Map();
  for (const [key, groupRows] of groupBy(data.rows, sameRunKey)) {
    const completeBykit = groupRows.filter((r) => r.tool === "bykit" && r.status === "complete");
    const chosen = completeBykit.sort((a, b) => (a.tokens ?? Infinity) - (b.tokens ?? Infinity))[0]
      ?? groupRows.find((r) => r.tool === "bykit");
    if (chosen) bykitBaselines.set(key, chosen);
  }

  function makeDelta(row, metric) {
    if (row.tool === "bykit") return null;
    const base = bykitBaselines.get(sameRunKey(row));
    const result = base ? verdict(base[metric], row[metric], metric) : null;
    if (!result) return null;
    const text = result.tone === "same" ? "Same as Bykit" : `Bykit: ${result.text}`;
    return element("span", text, `delta-badge ${result.tone === "good" ? "delta-better" : "delta-neutral"}`);
  }

  function renderRow(row, index, pageRows) {
    const line = document.createElement("tr");
    const groupKey = sameRunKey(row);
    const prevKey = index > 0 ? sameRunKey(pageRows[index - 1]) : null;
    const isGrouped = filters.sort.value === "workload";
    const isGroupStart = isGrouped && index > 0 && groupKey !== prevKey;
    const isSameGroup = isGrouped && index > 0 && groupKey === prevKey;
    if (isGroupStart) line.classList.add("group-start");
    if (row.tool === "bykit") line.classList.add("is-bykit");

    const nameCell = isSameGroup
      ? element("th", "Same workload", "workload-name same-group-workload")
      : withDetail("th", row.workload, `${platformLabels[rowPlatform(row)]}, ${row.suite}`, "workload-name");
    nameCell.scope = "row";
    const source = tools.get(row.tool);
    const toolNameClass = row.tool === "bykit" ? "tool-name bykit-tool" : "tool-name";
    const tool = withDetail("td", toolLabel(row.tool), [source?.versions?.[rowPlatform(row)] ?? source?.version, row.variant].filter(Boolean).join(", "), toolNameClass);
    const outputDetail = validNumber(row.outputTokens) ? `${integer.format(row.outputTokens)} output` : "";
    const tokenCell = withDetail("td", metricValue(row.tokens, "tokens"), outputDetail);
    const tokenDelta = makeDelta(row, "tokens");
    if (tokenDelta) tokenCell.append(tokenDelta);

    const medianCell = element("td", metricValue(row.medianMs, "medianMs"));
    const medianDelta = makeDelta(row, "medianMs");
    if (medianDelta) medianCell.append(medianDelta);

    const coverage = withDetail("td", metricValue(row.coverage, "coverage"), row.coverageLabel);
    const status = element("span", statusLabels[row.status] ?? statusLabels.unavailable, "row-status");
    status.dataset.status = row.status;
    const statusCell = document.createElement("td");
    statusCell.append(status);

    const samples = Array.isArray(row.samples) ? row.samples.length : row.samples;
    const detailText = [row.note, validNumber(samples) ? `${integer.format(samples)} runs.` : "",
      validNumber(row.writtenTokens) ? `${integer.format(row.writtenTokens)} tokens written to files.` : ""].filter(Boolean);
    if (detailText.length) {
      const detail = document.createElement("details");
      detail.append(element("summary", "Details"), element("p", detailText.join(" ")));
      statusCell.append(detail);
    }

    const resourceCell = (metric) => {
      const cell = element("td", metricValue(row[metric], metric));
      const delta = makeDelta(row, metric);
      if (delta) cell.append(delta);
      return cell;
    };
    line.append(nameCell, element("td", scaleLabels[row.scale] ?? row.scale), tool, tokenCell,
      medianCell, element("td", metricValue(row.p90Ms, "p90Ms")), resourceCell("cpuMs"), resourceCell("peakMb"), coverage, statusCell);
    return line;
  }

  function compareValue(row, metric) {
    return validNumber(row[metric]) ? metricValue(row[metric], metric) : "n/a";
  }

  function renderCompareRow(pair) {
    const { base, rival } = pair;
    const tr = document.createElement("tr");

    const task = withDetail("th", base.workload,
      `${platformLabels[rowPlatform(base)]}, ${(scaleLabels[base.scale] ?? base.scale).toLowerCase()}`, "workload-name");
    task.scope = "row";
    if (base.variant) task.append(element("code", base.variant, "compare-command"));

    const other = document.createElement("td");
    other.append(element("strong", toolLabel(rival.tool), "compare-tool"));
    if (rival.variant) other.append(element("code", rival.variant, "compare-command"));
    if (rival.status !== "complete") {
      const status = element("span", `${statusLabels[rival.status] ?? "Unavailable"} result`, "row-status");
      status.dataset.status = rival.status;
      other.append(status);
    }
    const notes = [
      validNumber(base.p90Ms) ? `Bykit p90 ${metricValue(base.p90Ms, "p90Ms")}.` : "",
      validNumber(rival.p90Ms) ? `${toolLabel(rival.tool)} p90 ${metricValue(rival.p90Ms, "p90Ms")}.` : "",
      rival.note || base.note || "",
    ].filter(Boolean);
    if (notes.length) {
      const detail = document.createElement("details");
      detail.append(element("summary", "Details"), element("p", notes.join(" ")));
      other.append(detail);
    }

    const headers = { tokens: "Tokens", medianMs: "Time", cpuMs: "CPU time", peakMb: "Peak memory" };
    const cells = ["tokens", "medianMs", "cpuMs", "peakMb"].map((metric) => {
      const cell = verdictCell(verdict(base[metric], rival[metric], metric), headers[metric]);
      if (cell.dataset.tone === "none") cell.firstChild.textContent = "Not compared";
      cell.append(element("small", `${compareValue(base, metric)} vs. ${compareValue(rival, metric)}`));
      return cell;
    });

    tr.append(task, other, ...cells);
    return tr;
  }

  function sortPairs(list, sortKey) {
    const copy = [...list];
    if (sortKey === "tokenSaving") {
      return copy.sort((a, b) => (b.tokSavePct ?? -1e9) - (a.tokSavePct ?? -1e9));
    }
    if (sortKey === "speedup") {
      return copy.sort((a, b) => (b.speedup ?? -1e9) - (a.speedup ?? -1e9));
    }
    if (sortKey === "tokens") {
      return copy.sort((a, b) => (a.base.tokens ?? Infinity) - (b.base.tokens ?? Infinity));
    }
    if (["medianMs", "p90Ms", "cpuMs", "peakMb"].includes(sortKey)) {
      return copy.sort((a, b) => (a.base[sortKey] ?? Infinity) - (b.base[sortKey] ?? Infinity));
    }
    if (sortKey === "cpuSaving" || sortKey === "memorySaving") {
      const key = sortKey === "cpuSaving" ? "cpuRatio" : "memRatio";
      return copy.sort((a, b) => (b[key] ?? -1e9) - (a[key] ?? -1e9));
    }
    const pairRank = (p) => {
      const bothComplete = p.base.status === "complete" && p.rival.status === "complete";
      const hasTok = p.tokSavePct !== null;
      const tier = bothComplete && hasTok ? 0 : bothComplete ? 1 : 2;
      const suite = (suitePriority.get(p.base.suite) ?? 9) + (platformPriority[rowPlatform(p.base)] ?? 30);
      return tier * 100 + suite;
    };
    return copy.sort((a, b) => pairRank(a) - pairRank(b));
  }

  function renderTable() {
    const isCompare = viewMode === "compare";
    compareTable.hidden = !isCompare;
    rawTable.hidden = isCompare;
    viewCompareBtn.setAttribute("aria-pressed", String(isCompare));
    viewRawBtn.setAttribute("aria-pressed", String(!isCompare));

    const items = isCompare ? pairs : matching;
    const count = items.length;
    const pages = Math.max(1, Math.ceil(count / pageSize));
    const start = (currentPage - 1) * pageSize;
    const end = Math.min(count, currentPage * pageSize);
    const pageItems = items.slice(start, end);

    if (isCompare) {
      compareBody.replaceChildren(...pageItems.map(renderCompareRow));
    } else {
      tableBody.replaceChildren(...pageItems.map((row, idx) => renderRow(row, idx, pageItems)));
    }
    tableWrapper.hidden = count === 0;
    matrixEmpty.hidden = count > 0;
    const unit = isCompare ? (count === 1 ? "comparison" : "comparisons") : (count === 1 ? "result" : "results");
    const resultLabel = `${integer.format(count)} ${unit}`;
    resultsCount.textContent = count > pageSize ? `${integer.format(start + 1)}–${integer.format(end)} of ${resultLabel}` : resultLabel;
    pageNumber.textContent = `Page ${currentPage} of ${pages}`;
    pagination.hidden = pages < 2;
    previousPage.disabled = currentPage === 1;
    nextPage.disabled = currentPage === pages;
    for (const column of tableWrapper.querySelectorAll("[data-sort]")) {
      if (column.dataset.sort === filters.sort.value && filters.sort.value !== "workload") {
        column.setAttribute("aria-sort", column.dataset.sort === "coverage" ? "descending" : "ascending");
      } else {
        column.removeAttribute("aria-sort");
      }
    }
  }

  function applyFilters() {
    const platformRows = activePlatform
      ? data.rows.filter((row) => rowPlatform(row) === activePlatform)
      : data.rows;
    const rawFiltered = platformRows.filter((row) =>
      (!filters.tool.value || row.tool === filters.tool.value) &&
      (!filters.workload.value || workloadKey(row) === filters.workload.value) &&
      (!filters.scale.value || row.scale === filters.scale.value) &&
      (!filters.status.value || row.status === filters.status.value));
    matching = sortByMetric(rawFiltered, filters.sort.value);

    const workloadAndScaleRows = platformRows.filter((row) =>
      (!filters.workload.value || workloadKey(row) === filters.workload.value) &&
      (!filters.scale.value || row.scale === filters.scale.value));
    pairs = sortPairs(
      buildAllPairs(workloadAndScaleRows).filter((p) =>
        (!filters.tool.value || filters.tool.value === "bykit" || p.rival.tool === filters.tool.value) &&
        (!filters.status.value || p.rival.status === filters.status.value || p.base.status === filters.status.value)),
      filters.sort.value,
    );

    currentPage = 1;
    for (const btn of platformButtons) {
      btn.setAttribute("aria-pressed", String(btn.dataset.platform === activePlatform));
    }
    renderOverview(platformRows);
    syncOverviewSelection();
    showChartGroups();
    renderTable();
  }

  for (const btn of platformButtons) {
    btn.addEventListener("click", () => {
      activePlatform = btn.dataset.platform;
      applyFilters();
    });
  }

  viewCompareBtn.addEventListener("click", () => {
    viewMode = "compare";
    currentPage = 1;
    renderTable();
  });
  viewRawBtn.addEventListener("click", () => {
    viewMode = "raw";
    currentPage = 1;
    renderTable();
  });

  for (const select of Object.values(filters)) select.addEventListener("change", applyFilters);
  chartMetric.addEventListener("change", renderChart);
  chartWorkload.addEventListener("change", renderChart);
  document.querySelector("#reset-results").addEventListener("click", () => {
    activePlatform = "";
    for (const select of Object.values(filters)) select.selectedIndex = 0;
    chartMetric.selectedIndex = 0;
    chartWorkload.selectedIndex = -1;
    applyFilters();
  });
  previousPage.addEventListener("click", () => {
    currentPage -= 1;
    renderTable();
    if (previousPage.disabled) nextPage.focus();
  });
  nextPage.addEventListener("click", () => {
    currentPage += 1;
    renderTable();
    if (nextPage.disabled) previousPage.focus();
  });

  applyFilters();
  renderExamples(data, applyFilters, toolLabel);
}

async function loadData() {
  loadMessage.textContent = "Loading benchmark results…";
  loadMessage.hidden = false;
  try {
    const response = await fetch("assets/benchmark-data.json");
    if (!response.ok) throw new Error(`Benchmark data returned ${response.status}`);
    const data = await response.json();
    if (!Array.isArray(data.rows) || !Array.isArray(data.tools)) throw new Error("Invalid benchmark result format");
    showRunMetadata(data);
    createDataExplorer(data);
    explorer.hidden = false;
    loadMessage.hidden = true;
  } catch {
    loadMessage.textContent = "The interactive results could not load. The full tables and raw data are linked below.";
  }
}

loadData();
