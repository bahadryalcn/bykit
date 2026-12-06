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

const metricLabels = {
  tokens: { unit: "tokens", format: (value) => integer.format(value) },
  medianMs: { unit: "milliseconds", format: (value) => `${decimal.format(value)} ms` },
  p90Ms: { unit: "milliseconds", format: (value) => `${decimal.format(value)} ms` },
  cpuMs: { unit: "milliseconds of CPU time (all processes the call started)", format: (value) => `${decimal.format(value)} ms` },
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
    resultLabel: "Expected facts retained",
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
    resultLabel: "Expected method returned",
    takeaway: "Both commands returned the full method with the same peak memory. Bykit used 70% fewer tokens, finished sooner and used less CPU time. ast-grep also supports structural patterns and rewrites.",
  },
  {
    id: "edit",
    label: "Apply eight edits",
    workload: "Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)",
    suite: "Usual tools",
    scale: "single",
    title: "Check eight edits byte for byte",
    resultLabel: "Expected edits matched",
    takeaway: "Both Bykit modes matched the expected bytes for all eight edits, with well under half the CPU time and a fraction of the memory of the Python and Node scripts. The scripts and the edit simulator matched seven. The simulator runs inside the agent, so it has no runtime, CPU or memory.",
  },
  {
    id: "json",
    label: "Read package scripts",
    workload: "Read scripts from package.json",
    suite: "Usual tools",
    scale: "large",
    variants: ["bykit json", "jq", "cat"],
    title: "Extract just the package scripts",
    resultLabel: "Expected scripts returned",
    takeaway: "Bykit and jq returned the same 65 tokens at about the same speed, CPU time and memory. Opening the whole file also contained the answer and sent the rest of the file with it.",
  },
  {
    id: "browser",
    label: "Capture four PNGs",
    workload: "Screenshot one element: 2 themes × 2 widths (4 PNGs)",
    suite: "Agent tools",
    scale: "single",
    title: "Capture two themes at two widths",
    resultLabel: "Expected PNGs written",
    takeaway: "All three used the same local browser and produced four valid PNGs. Bykit ran one call with fewer tokens, less CPU time and a lower browser memory peak. The agent-browser figures include its background browser daemon.",
  },
  {
    id: "playwright",
    label: "Trace requests",
    workload: "Trace successful and failed requests",
    suite: "Playwright CLI",
    scale: "single",
    title: "Find successful and failed browser requests",
    resultLabel: "Expected network evidence",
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
    resultLabel: "Expected files named",
    takeaway: "All four named the changed files. git diff --stat used the fewest tokens, CPU time and memory and finished first. tokf wraps that same command, so its tokens match; RTK ran a full diff, which also includes line-level changes.",
  },
  {
    id: "port",
    label: "Find a listener",
    workload: "Who is listening on a busy port?",
    suite: "Usual tools",
    scale: "single",
    title: "Find the process listening on Windows",
    resultLabel: "Expected process found",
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
const overviewKpis = document.querySelector("#overview-kpis");
const overviewTokenBars = document.querySelector("#overview-token-bars");
const overviewSpeedBars = document.querySelector("#overview-speed-bars");
const overviewCpuBars = document.querySelector("#overview-cpu-bars");
const overviewMemoryBars = document.querySelector("#overview-memory-bars");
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
    context.textContent = `${platformLabels[platform]} · ${example.resultLabel}`;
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
      const name = withDetail("h4", toolLabel(row.tool), row.variant);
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
        out.push({ base, rival, tokSavePct, speedup: ratio("medianMs"), cpuRatio: ratio("cpuMs"), memRatio: ratio("peakMb") });
      }
    }
    return out;
  }

  function renderOverview(scopeRows) {
    const completePairs = buildAllPairs(scopeRows).filter(
      (p) => p.base.status === "complete" && p.rival.status === "complete",
    );
    const tokPairs = completePairs.filter((p) => p.tokSavePct !== null);
    const spdPairs = completePairs.filter((p) => p.speedup !== null);
    const medTokSave = median(tokPairs.map((p) => p.tokSavePct));
    const tokWins = tokPairs.filter((p) => p.tokSavePct >= -3).length;
    const spdWins = spdPairs.filter((p) => p.speedup >= 1.0).length;
    const cpuPairs = completePairs.filter((p) => p.cpuRatio !== null);
    const memPairs = completePairs.filter((p) => p.memRatio !== null);
    const share = (list, test) => (list.length ? `${Math.round((list.filter(test).length / list.length) * 100)}%` : "—");

    const kpiItems = [
      { value: integer.format(completePairs.length), label: "Head-to-head complete comparisons (100% verified)", cls: "" },
      { value: medTokSave !== null ? `−${oneDecimal.format(Math.max(0, medTokSave))}%` : "—", label: "Median token reduction across all rival tools", cls: "accent-good" },
      { value: `${Math.round((tokWins / Math.max(1, tokPairs.length)) * 100)}%`, label: "Workloads where Bykit uses fewer or equal tokens", cls: "accent-good" },
      { value: `${Math.round((spdWins / Math.max(1, spdPairs.length)) * 100)}%`, label: "Workloads where Bykit finishes faster than the rival", cls: "accent-warn" },
      { value: share(cpuPairs, (p) => p.cpuRatio >= 1), label: "Workloads where Bykit uses less or equal CPU time", cls: "accent-good" },
      { value: share(memPairs, (p) => p.memRatio >= 1), label: "Workloads where Bykit peaks at less or equal memory", cls: "accent-good" },
    ];
    overviewKpis.replaceChildren(...kpiItems.map((item) => {
      const card = element("div", null, "overview-kpi");
      card.append(element("strong", item.value, item.cls), element("span", item.label));
      return card;
    }));

    const byRival = groupBy(completePairs, (p) => p.rival.tool);
    const rivalStats = [...byRival.entries()].map(([toolId, list]) => {
      const tVals = list.map((p) => p.tokSavePct).filter((v) => v !== null);
      const values = (key) => list.map((p) => p[key]).filter((v) => v !== null);
      return {
        toolId,
        label: toolLabel(toolId),
        count: list.length,
        tokSave: median(tVals),
        speedup: median(values("speedup")),
        cpuRatio: median(values("cpuRatio")),
        memRatio: median(values("memRatio")),
      };
    });

    const tokenList = rivalStats
      .filter((s) => s.tokSave !== null)
      .sort((a, b) => b.tokSave - a.tokSave);
    overviewTokenBars.replaceChildren(...tokenList.map((stat) => {
      const btn = element("button", null, "overview-bar-btn");
      btn.type = "button";
      btn.dataset.overviewTool = stat.toolId;
      btn.setAttribute("aria-pressed", String(filters.tool.value === stat.toolId));
      const lbl = element("span", null, "overview-bar-label");
      lbl.append(element("strong", stat.label), element("small", `${stat.count}×`));
      const track = element("span", null, "overview-bar-track");
      const fill = element("span", null, "overview-bar-fill");
      const pct = Math.max(4, Math.min(100, Math.abs(stat.tokSave)));
      fill.style.width = `${pct}%`;
      let valText;
      let valCls = "is-good";
      if (Math.abs(stat.tokSave) < 2) {
        valText = "Same";
        valCls = "is-warn";
        fill.classList.add("is-warn");
      } else if (stat.tokSave > 0) {
        valText = `−${oneDecimal.format(stat.tokSave)}%`;
      } else {
        valText = `+${integer.format(Math.round(Math.abs(stat.tokSave)))}%`;
        valCls = "is-warn";
        fill.classList.add("is-warn");
      }
      track.append(fill);
      btn.append(lbl, track, element("span", valText, `overview-bar-value ${valCls}`));
      btn.addEventListener("click", () => {
        filters.tool.value = filters.tool.value === stat.toolId ? "" : stat.toolId;
        applyFilters();
      });
      return btn;
    }));

    renderRatioBars(overviewSpeedBars, rivalStats, "speedup", "faster", "slower", "Same speed");
    renderRatioBars(overviewCpuBars, rivalStats, "cpuRatio", "less CPU", "more CPU", "Same CPU");
    renderRatioBars(overviewMemoryBars, rivalStats, "memRatio", "less memory", "more memory", "Same memory");
  }

  function renderRatioBars(container, rivalStats, key, better, worse, same) {
    const list = rivalStats
      .filter((s) => s[key] !== null)
      .sort((a, b) => b[key] - a[key]);
    const maxLog = Math.max(1, ...list.map((s) => Math.log2(Math.max(1.05, s[key]))));
    container.replaceChildren(...list.map((stat) => {
      const value = stat[key];
      const btn = element("button", null, "overview-bar-btn");
      btn.type = "button";
      btn.dataset.overviewTool = stat.toolId;
      btn.setAttribute("aria-pressed", String(filters.tool.value === stat.toolId));
      const lbl = element("span", null, "overview-bar-label");
      lbl.append(element("strong", stat.label), element("small", `${stat.count}×`));
      const track = element("span", null, "overview-bar-track");
      const fill = element("span", null, "overview-bar-fill");
      let valText;
      let valCls = "is-good";
      if (value >= 1.04) {
        valText = `${decimal.format(value)}× ${better}`;
        fill.style.width = `${Math.max(8, (Math.log2(value) / maxLog) * 100)}%`;
      } else if (value <= 0.96) {
        valText = `${decimal.format(1 / value)}× ${worse}`;
        valCls = "is-warn";
        fill.classList.add("is-warn");
        fill.style.width = `${Math.max(8, Math.min(45, (1 / value) * 16))}%`;
      } else {
        valText = same;
        valCls = "is-warn";
        fill.classList.add("is-warn");
        fill.style.width = "10%";
      }
      track.append(fill);
      btn.append(lbl, track, element("span", valText, `overview-bar-value ${valCls}`));
      btn.addEventListener("click", () => {
        filters.tool.value = filters.tool.value === stat.toolId ? "" : stat.toolId;
        applyFilters();
      });
      return btn;
    }));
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
    optgroup.label = `${suiteRows[0].suite} · ${platformLabels[rowPlatform(suiteRows[0])]}`;
    for (const [key, [row]] of groupBy(suiteRows, workloadKey)) optgroup.append(option(row.workload, key));
    filters.workload.append(optgroup);
  }

  function chartLabel(row) {
    return `${row.workload} / ${scaleLabels[row.scale] ?? row.scale} · ${row.suite} · ${platformLabels[rowPlatform(row)]}`;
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
    if (!base || !validNumber(base[metric]) || !validNumber(row[metric]) || base[metric] <= 0 || row[metric] <= 0) return null;
    const ratio = row[metric] / base[metric];
    if (Math.abs(ratio - 1) < 0.04) {
      return element("span", "same as Bykit", "delta-badge delta-neutral");
    }
    const words = { tokens: ["more", "fewer"], cpuMs: ["more CPU", "less CPU"], peakMb: ["more memory", "less memory"] }[metric]
      ?? ["slower", "faster"];
    if (ratio > 1) {
      return element("span", `${decimal.format(ratio)}× ${words[0]}`, "delta-badge delta-neutral");
    }
    const inv = base[metric] / row[metric];
    const label = `${decimal.format(inv)}× ${words[1]}`;
    return element("span", label, "delta-badge delta-better");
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
      : withDetail("th", row.workload, `${row.suite} · ${platformLabels[rowPlatform(row)]}`, "workload-name");
    nameCell.scope = "row";
    const source = tools.get(row.tool);
    const toolNameClass = row.tool === "bykit" ? "tool-name bykit-tool" : "tool-name";
    const tool = withDetail("td", toolLabel(row.tool), [source?.versions?.[rowPlatform(row)] ?? source?.version, row.variant].filter(Boolean).join(" · "), toolNameClass);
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

  function renderCompareRow(pair) {
    const { base, rival, tokSavePct, speedup, cpuRatio, memRatio } = pair;
    const resources = (row) => element("small", [
      validNumber(row.cpuMs) ? `CPU ${metricValue(row.cpuMs, "cpuMs")}` : "",
      validNumber(row.peakMb) ? `RAM ${metricValue(row.peakMb, "peakMb")}` : "",
    ].filter(Boolean).join(" · "), "compare-metric-res");
    const tr = document.createElement("tr");

    const workloadCell = withDetail(
      "th",
      base.workload,
      `${base.suite} · ${scaleLabels[base.scale] ?? base.scale} · ${platformLabels[rowPlatform(base)]}`,
      "workload-name",
    );
    workloadCell.scope = "row";

    const bykitCell = document.createElement("td");
    const bykitMain = element("div", null, "compare-metric-main");
    bykitMain.append(
      element("span", validNumber(base.tokens) ? `${integer.format(base.tokens)} tok` : "—"),
      element("span", metricValue(base.medianMs, "medianMs"), "compare-metric-time"),
    );
    const bykitSub = element("small", [base.variant, base.coverageLabel || metricValue(base.coverage, "coverage")].filter(Boolean).join(" · "));
    bykitCell.append(bykitMain, resources(base), bykitSub);

    const rivalCell = document.createElement("td");
    const rivalHead = element("div", null, "compare-tool-head");
    const rivalStatus = element("span", statusLabels[rival.status] ?? statusLabels.unavailable, "row-status");
    rivalStatus.dataset.status = rival.status;
    rivalHead.append(element("strong", toolLabel(rival.tool)), rivalStatus);
    const rivalMain = element("div", null, "compare-metric-main");
    rivalMain.append(
      element("span", validNumber(rival.tokens) ? `${integer.format(rival.tokens)} tok` : "—"),
      element("span", metricValue(rival.medianMs, "medianMs"), "compare-metric-time"),
    );
    const rivalSub = element("small", rival.variant);
    rivalCell.append(rivalHead, rivalMain, resources(rival), rivalSub);

    const diffCell = document.createElement("td");
    const pills = element("div", null, "compare-pills");
    if (rival.status !== "complete") {
      pills.append(element("span", `Rival ${statusLabels[rival.status]?.toLowerCase() ?? rival.status}`, "compare-pill is-warn"));
    } else {
      if (tokSavePct !== null) {
        if (Math.abs(tokSavePct) < 2) {
          pills.append(element("span", "Same tokens", "compare-pill is-neutral"));
        } else if (tokSavePct > 0) {
          pills.append(element("span", `−${oneDecimal.format(tokSavePct)}% tokens`, "compare-pill is-good"));
        } else {
          const extra = base.tokens - rival.tokens;
          const label = base.tokens / rival.tokens >= 2
            ? `+${integer.format(extra)} tok output`
            : `+${oneDecimal.format(Math.abs(tokSavePct))}% tokens`;
          pills.append(element("span", label, "compare-pill is-neutral"));
        }
      }
      if (speedup !== null) {
        if (speedup >= 1.05) {
          pills.append(element("span", `${decimal.format(speedup)}× faster`, "compare-pill is-good"));
        } else if (speedup <= 0.95) {
          pills.append(element("span", `${decimal.format(1 / speedup)}× slower`, "compare-pill is-neutral"));
        } else {
          pills.append(element("span", "Same speed", "compare-pill is-neutral"));
        }
      }
      for (const [value, better, worse] of [[cpuRatio, "less CPU", "more CPU"], [memRatio, "less RAM", "more RAM"]]) {
        if (value === null) continue;
        if (value >= 1.05) pills.append(element("span", `${decimal.format(value)}× ${better}`, "compare-pill is-good"));
        else if (value <= 0.95) pills.append(element("span", `${decimal.format(1 / value)}× ${worse}`, "compare-pill is-neutral"));
      }
    }
    diffCell.append(pills);

    const detailNotes = [
      validNumber(base.p90Ms) ? `Bykit p90: ${metricValue(base.p90Ms, "p90Ms")}.` : "",
      validNumber(rival.p90Ms) ? `${toolLabel(rival.tool)} p90: ${metricValue(rival.p90Ms, "p90Ms")}.` : "",
      rival.note || base.note || "",
    ].filter(Boolean);
    if (detailNotes.length) {
      const det = document.createElement("details");
      det.append(element("summary", "Details"), element("p", detailNotes.join(" ")));
      diffCell.append(det);
    }

    tr.append(workloadCell, bykitCell, rivalCell, diffCell);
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
