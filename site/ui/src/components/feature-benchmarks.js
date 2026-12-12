const picker = document.querySelector("#feature-benchmarks-file");
const clear = document.querySelector("#feature-benchmarks-clear");
const status = document.querySelector("#feature-benchmarks-status");
const report = document.querySelector("#feature-benchmarks-report");
const limit = 1024 * 1024;
const timing = new Intl.NumberFormat(undefined, { maximumFractionDigits: 3 });

function isText(value) {
  return typeof value === "string" && value.length > 0 && value.length <= 500;
}

function isSeries(value) {
  return value && isText(value.name) && Array.isArray(value.samples)
    && value.samples.length > 0 && value.samples.length <= 60
    && value.samples.every(sample => sample && (
      sample.status === "verified"
        ? Number.isFinite(sample.ms) && sample.ms >= 0
        : ["failed", "unavailable"].includes(sample.status) && isText(sample.detail)
    ));
}

function isReport(value) {
  if (!value || value.schema_version !== 1 || !isText(value.generated_at)
    || !Number.isFinite(Date.parse(value.generated_at))
    || !["system", "machine", "bykit"].every(key => isText(value.environment?.[key]))
    || typeof value.environment.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(value.environment.sha256)
    || !Array.isArray(value.probes) || value.probes.length > 30
    || !value.probes.every(probe => isSeries(probe) && isText(probe.task))
    || !Array.isArray(value.errors) || value.errors.length > 10 || !value.errors.every(isText)) {
    return false;
  }
  const browser = value.browser;
  if (browser === null) return value.probes.length > 0 || value.errors.length > 0;
  if (!browser || !isText(browser.task) || !Array.isArray(browser.arms) || browser.arms.length !== 3
    || !browser.arms.every(arm => isSeries(arm) && [1, 3].includes(arm.calls))
    || !Array.isArray(browser.cleanup) || browser.cleanup.length > 3 || !browser.cleanup.every(isText)
    || !Array.isArray(browser.orders) || browser.orders.length % 6 !== 0) return false;

  const names = new Set(browser.arms.map(arm => arm.name));
  const counts = new Map();
  for (const order of browser.orders) {
    if (!Array.isArray(order) || order.length !== 3 || new Set(order).size !== 3
      || !order.every(name => names.has(name))) return false;
    const key = JSON.stringify(order);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return names.size === 3 && counts.size === 6
    && [...counts.values()].every(count => count * 6 === browser.orders.length)
    && browser.arms.every(arm => arm.samples.length === browser.orders.length);
}

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function median(series) {
  if (!series.samples.every(sample => sample.status === "verified")) return null;
  const times = series.samples.map(sample => sample.ms).sort((a, b) => a - b);
  const middle = Math.floor(times.length / 2);
  return times.length % 2 ? times[middle] : times[middle - 1] / 2 + times[middle] / 2;
}

function issues(label, messages) {
  const details = element("details");
  const list = element("ul");
  for (const message of messages) list.append(element("li", message));
  details.append(element("summary", label), list);
  return details;
}

function seriesRow(series, ms, max) {
  const row = element("li");
  const header = element("div", undefined, "feature-benchmarks-row");
  header.append(
    element("strong", series.name),
    element("span", ms === null ? "Median unavailable" : `${timing.format(ms)} ms`, "feature-benchmarks-time"),
  );
  row.append(header);
  if (max > 0) {
    const bar = element("meter");
    bar.max = max;
    bar.value = ms;
    bar.setAttribute("aria-hidden", "true");
    row.append(bar);
  }
  if (series.task) row.append(element("div", series.task));
  const verified = series.samples.filter(sample => sample.status === "verified").length;
  const calls = series.calls ? ` · ${series.calls} ${series.calls === 1 ? "call" : "calls"} per round` : "";
  row.append(element("small", `${verified}/${series.samples.length} verified${calls}`));

  const failures = new Map();
  for (const sample of series.samples) {
    if (sample.status === "verified") continue;
    const message = `${sample.status === "failed" ? "Failed" : "Unavailable"} · ${sample.detail}`;
    failures.set(message, (failures.get(message) ?? 0) + 1);
  }
  if (failures.size) {
    row.append(issues("Verification details", [...failures].map(([message, count]) => (
      count === 1 ? message : `${message} (${count} rounds)`
    ))));
  }
  return row;
}

function render(value) {
  const { bykit, system, machine, sha256 } = value.environment;
  const date = new Date(value.generated_at);
  const stamp = element("time", date.toLocaleString());
  stamp.dateTime = date.toISOString();
  const metadata = element("p", undefined, "feature-benchmarks-note");
  metadata.append(`${bykit} · ${system} ${machine} · `, stamp);
  const identity = element("details");
  identity.append(element("summary", `Executable SHA-256 · ${sha256.slice(0, 12)}`), element("p", sha256));
  report.replaceChildren(metadata, identity);
  if (value.errors.length) report.append(issues("Suite errors", value.errors));

  if (value.browser) {
    const { task, arms, cleanup } = value.browser;
    const list = element("ul", undefined, "feature-benchmarks-list");
    const medians = arms.map(median);
    const comparable = cleanup.length === 0 && medians.every(ms => ms !== null);
    const max = comparable ? Math.max(...medians) : 0;
    report.append(
      element("h3", "Browser workflow"),
      element("div", task),
      element("p", "Three clicks and six assertions. Warm medians exclude setup and cleanup.", "feature-benchmarks-note"),
    );
    if (!comparable) {
      report.append(element("p", "Comparison requires complete verification in all three methods."));
    }
    if (cleanup.length) report.append(issues("Session cleanup issues", cleanup));
    arms.forEach((arm, index) => list.append(seriesRow(arm, comparable ? medians[index] : null, max)));
    report.append(list);
  }

  if (value.probes.length) {
    const list = element("ul", undefined, "feature-benchmarks-list");
    for (const probe of value.probes) list.append(seriesRow(probe, median(probe), 0));
    report.append(
      element("h3", "Command verification"),
      element("p", "Independent fixtures with a median per command.", "feature-benchmarks-note"),
      list,
    );
  }
  report.hidden = false;
}

let selection = 0;
picker.addEventListener("change", async () => {
  const file = picker.files[0];
  if (!file) return;
  const current = ++selection;
  report.hidden = true;
  report.replaceChildren();
  clear.hidden = false;
  status.textContent = "Reading report…";
  try {
    if (file.size > limit) throw new Error("Choose a report under 1 MB.");
    const value = JSON.parse(await file.text());
    if (current !== selection) return;
    if (!isReport(value)) throw new Error("Choose a valid Bykit feature benchmark report.");
    render(value);
    status.textContent = "Local report loaded.";
  } catch (error) {
    if (current !== selection) return;
    status.textContent = error instanceof SyntaxError ? "The report contains invalid JSON." : error.message;
  }
});

clear.addEventListener("click", () => {
  selection += 1;
  picker.value = "";
  report.replaceChildren();
  report.hidden = true;
  status.textContent = "Local report cleared.";
  picker.focus();
  clear.hidden = true;
});
