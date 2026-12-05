const integer = new Intl.NumberFormat("en");
const decimal = new Intl.NumberFormat("en", { maximumFractionDigits: 2 });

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
    takeaway: "The raw command returned every fact with the shortest median. Bykit retained the same facts in a smaller response. The two RTK filters shown retained fewer expected facts on this fixture.",
  },
  {
    id: "symbol",
    label: "Read one method",
    workload: "Read one complete TypeScript method by name",
    suite: "Specialized CLI tools (Windows)",
    scale: "small",
    variants: ["bykit read --symbol", "ast-grep scan"],
    title: "Read a complete TypeScript method",
    resultLabel: "Expected method returned",
    takeaway: "Both commands returned the full method. This test requests one named declaration. ast-grep also supports structural patterns and rewrites.",
  },
  {
    id: "edit",
    label: "Apply eight edits",
    workload: "Edit files: the 8 benchmark edit tasks, run back to back (byte-identical result)",
    suite: "Usual tools",
    scale: "single",
    title: "Check eight edits byte for byte",
    resultLabel: "Expected edits matched",
    takeaway: "Both tested Bykit modes matched the expected bytes for all eight edits. The comparison scripts and the edit simulator matched seven. The simulator has no measured runtime.",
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
    takeaway: "Bykit and jq had the same token count. Opening the whole file also contained the right answer and sent the rest of the file with it.",
  },
  {
    id: "browser",
    label: "Capture four PNGs",
    workload: "Screenshot one element: 2 themes × 2 widths (4 PNGs)",
    suite: "Agent tools",
    scale: "single",
    title: "Capture two themes at two widths",
    resultLabel: "Expected PNGs written",
    takeaway: "All three invocations used the same local browser and produced four valid PNGs. Bykit and agent-browser batch each ran as one CLI call.",
  },
  {
    id: "playwright",
    label: "Trace requests",
    workload: "Trace successful and failed requests",
    suite: "Playwright CLI (Windows)",
    scale: "single",
    title: "Find successful and failed browser requests",
    resultLabel: "Expected network evidence",
    takeaway: "Both commands recovered the expected request evidence. This timing includes the browser workflow in the fixture.",
  },
  {
    id: "diff",
    label: "Review changed files",
    workload: "What changed? (60 modified files)",
    suite: "tokf (WSL2)",
    scale: "large",
    title: "Identify 60 changed files",
    resultLabel: "Expected files named",
    takeaway: "All four named the changed files. Git diff --stat used the fewest tokens and finished first here. RTK ran a full diff, which also includes line-level changes.",
  },
  {
    id: "port",
    label: "Find a listener",
    workload: "Who is listening on port 58591?",
    suite: "Usual tools",
    scale: "single",
    title: "Find the process listening on Windows",
    resultLabel: "Expected process found",
    takeaway: "Bykit, PowerShell and Windows netstat each found the process. The PowerShell measurement includes its command startup. lsof was unavailable for this Windows run.",
  },
  {
    id: "project-symbol",
    label: "Project symbol",
    workload: "Locate and read one project symbol",
    suite: "Bykit workflows & performance (Windows)",
    scale: "large",
    title: "Find and read a symbol in one call",
    resultLabel: "Expected symbol matched",
    takeaway: "Replacing a two-call find + read --symbol flow with bykit symbol NAME src --body cut total tokens by 85.6% (396 to 57) and reduced median runtime from 86.77 ms to 56.60 ms.",
  },
  {
    id: "log-scan",
    label: "200k ANSI log",
    workload: "Saved log scan · 200,000 ANSI lines with --match",
    suite: "Bykit workflows & performance (Windows)",
    scale: "large",
    title: "Scan a 200,000-line colored log with --match",
    resultLabel: "Expected diagnostics matched",
    takeaway: "Byte-level ANSI stripping and SIMD Aho-Corasick prefiltering sped up 200,000-line colored log scans by 3.70× (173.98 ms to 46.97 ms) with byte-identical diagnostic output.",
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
const tableBody = document.querySelector("#result-rows");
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
  return JSON.stringify([row.suite, row.workload]);
}

function sameRunKey(row) {
  return JSON.stringify([row.suite, row.workload, row.scale]);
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

function sortByMetric(rows, key) {
  const ordered = [...rows];
  if (key === "workload") return ordered;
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
    const candidates = data.rows.filter((row) => row.suite === example.suite && row.workload === example.workload && row.scale === example.scale);
    const rows = example.variants
      ? example.variants.flatMap((variant) => candidates.filter((row) => row.variant === variant))
      : candidates;
    title.textContent = example.title;
    const environment = example.suite === "tokf (WSL2)" ? "WSL2 Ubuntu" : "Windows 11";
    context.textContent = `${environment} · ${example.resultLabel}`;
    if (rows.length === 0) {
      toolGrid.replaceChildren();
      takeaway.textContent = "This example is unavailable in the current data. Open the matrix for the rest of the results.";
      return;
    }
    takeaway.textContent = example.takeaway;
    const maxTokens = Math.max(1, ...rows.filter((row) => validNumber(row.tokens)).map((row) => row.tokens));
    const maxMedian = Math.max(1, ...rows.filter((row) => validNumber(row.medianMs)).map((row) => row.medianMs));
    toolGrid.replaceChildren(...rows.map((row) => {
      const card = element("article", null, "example-tool");
      card.dataset.tool = row.tool;
      const name = withDetail("h4", toolLabel(row.tool), row.variant);
      const measures = element("dl", null, "example-measures");
      measures.append(renderMetric(row, "medianMs", "Median time", maxMedian), renderMetric(row, "tokens", "Total tokens", maxTokens));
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
    filters.workload.value = workloadKey(activeExample);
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
  let groups = new Map();
  let currentPage = 1;

  const usedTools = new Set(data.rows.map((row) => row.tool));
  filters.tool.append(...[...usedTools].map((id) => option(toolLabel(id), id)));
  filters.scale.append(...scales.map((id) => option(scaleLabels[id] ?? id, id)));
  for (const [suite, suiteRows] of groupBy(data.rows, (row) => row.suite)) {
    const optgroup = document.createElement("optgroup");
    optgroup.label = suite;
    for (const [key, [row]] of groupBy(suiteRows, workloadKey)) optgroup.append(option(row.workload, key));
    filters.workload.append(optgroup);
  }

  function chartLabel(row) {
    return `${row.workload} / ${scaleLabels[row.scale] ?? row.scale} · ${row.suite}`;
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

  function renderRow(row) {
    const line = document.createElement("tr");
    const nameCell = withDetail("th", row.workload, row.suite, "workload-name");
    nameCell.scope = "row";
    const source = tools.get(row.tool);
    const toolNameClass = row.tool === "bykit" ? "tool-name bykit-tool" : "tool-name";
    const tool = withDetail("td", toolLabel(row.tool), [source?.version, row.variant].filter(Boolean).join(" · "), toolNameClass);
    const outputDetail = validNumber(row.outputTokens) ? `${integer.format(row.outputTokens)} output` : "";
    const tokenCell = withDetail("td", metricValue(row.tokens, "tokens"), outputDetail);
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

    line.append(nameCell, element("td", scaleLabels[row.scale] ?? row.scale), tool, tokenCell,
      element("td", metricValue(row.medianMs, "medianMs")), element("td", metricValue(row.p90Ms, "p90Ms")), coverage, statusCell);
    return line;
  }

  function renderTable() {
    const count = matching.length;
    const pages = Math.max(1, Math.ceil(count / pageSize));
    const start = (currentPage - 1) * pageSize;
    const end = Math.min(count, currentPage * pageSize);
    tableBody.replaceChildren(...matching.slice(start, end).map(renderRow));
    tableWrapper.hidden = count === 0;
    matrixEmpty.hidden = count > 0;
    const resultLabel = `${integer.format(count)} ${count === 1 ? "result" : "results"}`;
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
    matching = sortByMetric(data.rows.filter((row) =>
      (!filters.tool.value || row.tool === filters.tool.value) &&
      (!filters.workload.value || workloadKey(row) === filters.workload.value) &&
      (!filters.scale.value || row.scale === filters.scale.value) &&
      (!filters.status.value || row.status === filters.status.value)), filters.sort.value);
    currentPage = 1;
    showChartGroups();
    renderTable();
  }

  for (const select of Object.values(filters)) select.addEventListener("change", applyFilters);
  chartMetric.addEventListener("change", renderChart);
  chartWorkload.addEventListener("change", renderChart);
  document.querySelector("#reset-results").addEventListener("click", () => {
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
