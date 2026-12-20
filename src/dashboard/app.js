(function () {
  "use strict";

  const TOKEN_KEY = "bykit_dashboard_token";
  const EST_KEY = "bykit_dashboard_estimator_v1";
  const SVG_NS = "http://www.w3.org/2000/svg";

  const PRESETS = {
    "claude-sonnet": { cpt: 4.0, price: 3.0 },
    "claude-opus": { cpt: 4.0, price: 15.0 },
    "gpt-4o": { cpt: 4.0, price: 2.5 },
    "gemini-pro": { cpt: 4.0, price: 1.25 },
  };

  let token = extractToken();
  let activeSince = null;
  let activeMetric = "calls";
  let lastReport = null;

  function extractToken() {
    const hash = window.location.hash || "";
    if (hash.length > 1) {
      const params = new URLSearchParams(hash.slice(1));
      const found = params.get("t");
      if (found) {
        try {
          window.sessionStorage.setItem(TOKEN_KEY, found);
        } catch (_) {}
        try {
          window.history.replaceState(
            null,
            "",
            window.location.pathname + window.location.search
          );
        } catch (_) {}
        return found;
      }
    }
    try {
      return window.sessionStorage.getItem(TOKEN_KEY) || "";
    } catch (_) {
      return "";
    }
  }

  function fmtInt(n) {
    return Number(n || 0).toLocaleString();
  }

  function fmtCompact(n) {
    const v = Number(n || 0);
    if (v >= 1_000_000_000) return (v / 1_000_000_000).toFixed(2) + "B";
    if (v >= 1_000_000) return (v / 1_000_000).toFixed(2) + "M";
    if (v >= 10_000) return (v / 1_000).toFixed(1) + "k";
    return v.toLocaleString();
  }

  function fmtBytes(n) {
    if (n < 0) return "-" + fmtBytes(-n);
    const v = Number(n || 0);
    if (v >= 1_073_741_824) return (v / 1_073_741_824).toFixed(2) + " GiB";
    if (v >= 1_048_576) return (v / 1_048_576).toFixed(2) + " MiB";
    if (v >= 1024) return (v / 1024).toFixed(1) + " KiB";
    return v + " B";
  }

  function fmtDuration(ms) {
    const v = Number(ms || 0);
    if (v >= 60_000) return (v / 60_000).toFixed(1) + "m";
    if (v >= 1_000) return (v / 1_000).toFixed(2) + "s";
    return v + " ms";
  }

  function setError(message) {
    const el = document.getElementById("error-banner");
    const pill = document.getElementById("status-pill");
    if (message) {
      el.textContent = message;
      el.classList.remove("hidden");
      pill.textContent = "Error";
      pill.className = "pill pill-err";
    } else {
      el.textContent = "";
      el.classList.add("hidden");
    }
  }

  function setActiveRangeButton(since) {
    const key = since || "all";
    document.querySelectorAll(".range-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.since === key);
    });
  }

  function byteChange(raw, printed) {
    if (!raw) return "—";
    if (raw === printed) return "No change";
    const magnitude = 100 * Math.abs(raw - printed) / raw;
    return magnitude.toFixed(2) + (printed < raw ? "% smaller" : "% larger");
  }

  function renderKpis(report) {
    const t = report.totals || {};
    const run = t.runOutput || { count: 0, rawBytes: 0, outChars: 0, kinds: {} };
    const pct = ((t.failureRate || 0) * 100).toFixed(1) + "%";

    document.getElementById("kpi-calls").textContent = fmtInt(t.calls);
    document.getElementById("kpi-calls-sub").textContent =
      report.since ? "Window: last " + report.since : "Window: all recorded history";

    document.getElementById("kpi-failures").textContent = fmtInt(t.failures);
    document.getElementById("kpi-failures-sub").textContent = pct + " failure rate";

    document.getElementById("kpi-truncated").textContent =
      fmtCompact(t.truncatedChars) + " chars";
    document.getElementById("kpi-truncated-sub").textContent =
      fmtInt(t.outChars) + " output chars printed";

    const measured = Object.values(report.agents || {}).filter(a => a.measured);
    const sum = key => measured.reduce((acc, a) => acc + a[key], 0);
    const raw = sum("rawBytes");
    const printed = sum("outBytes");
    if (measured.length) {
      document.getElementById("kpi-run").textContent = byteChange(raw, printed);
      document.getElementById("kpi-run-sub").textContent =
        fmtBytes(raw) + " logged · " + fmtBytes(printed) + " printed · " +
        fmtInt(sum("measured")) + " measured";
    } else if (run.count) {
      document.getElementById("kpi-run").textContent = fmtBytes(run.rawBytes);
      document.getElementById("kpi-run-sub").textContent = "Raw logs only · printed byte counts unavailable";
    } else {
      document.getElementById("kpi-run").textContent = "0 measured";
      document.getElementById("kpi-run-sub").textContent =
        "No measured run/check invocations in window";
    }

    document.getElementById("kpi-latency").textContent = fmtDuration(t.medianMs);
    document.getElementById("kpi-latency-sub").textContent =
      "Total: " + fmtDuration(t.totalMs);
  }

  function buildReductionCell(measuredCalls, reductionPct) {
    const td = document.createElement("td");
    td.className = "num";
    if (!measuredCalls) {
      td.className = "num muted";
      td.textContent = "unmeasured";
      return td;
    }
    const pct = Math.max(0, Math.min(100, Number(reductionPct || 0)));
    const wrap = document.createElement("div");
    wrap.className = "savings-bar-cell";

    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("class", "savings-bar-svg");
    svg.setAttribute("viewBox", "0 0 100 8");
    svg.setAttribute("aria-hidden", "true");

    const track = document.createElementNS(SVG_NS, "rect");
    track.setAttribute("x", "0");
    track.setAttribute("y", "0");
    track.setAttribute("width", "100");
    track.setAttribute("height", "8");
    track.setAttribute("rx", "4");
    track.setAttribute("class", "savings-bar-track");
    svg.appendChild(track);

    if (pct > 0) {
      const fill = document.createElementNS(SVG_NS, "rect");
      fill.setAttribute("x", "0");
      fill.setAttribute("y", "0");
      fill.setAttribute("width", pct.toFixed(1));
      fill.setAttribute("height", "8");
      fill.setAttribute("rx", "4");
      fill.setAttribute("class", "savings-bar-fill");
      svg.appendChild(fill);
    }

    const label = document.createElement("span");
    label.className = "savings-bar-pct";
    label.textContent = Number(reductionPct || 0).toFixed(1) + "%";

    wrap.appendChild(svg);
    wrap.appendChild(label);
    td.appendChild(wrap);
    return td;
  }

  function renderSavings(report) {
    const s = report.savings || {};
    const totalCalls = Number(s.totalCalls || 0);
    const measuredCalls = Number(s.measuredCalls || 0);
    const rawBytes = Number(s.rawBytes || 0);
    const emittedBytes = Number(s.emittedBytes || 0);
    const savedBytes = Number(s.savedBytes || 0);
    const estTokens = Number(s.estTokensSaved || 0);
    const reductionPct = Number(s.reductionPct || 0);
    const errorRatePct = Number(s.errorRatePct || 0);
    const medianMs = Number(s.medianMs || 0);

    if (measuredCalls > 0) {
      document.getElementById("savings-bytes").textContent = fmtBytes(savedBytes);
      document.getElementById("savings-bytes-sub").textContent =
        fmtBytes(rawBytes) + " raw → " + fmtBytes(emittedBytes) + " emitted";
      document.getElementById("savings-tokens").textContent =
        "~" + fmtCompact(estTokens);
      document.getElementById("savings-tokens-sub").textContent =
        fmtInt(estTokens) + " est. tokens (~bytes/4)";
      document.getElementById("savings-reduction").textContent =
        reductionPct.toFixed(1) + "%";
      document.getElementById("savings-reduction-sub").textContent =
        fmtInt(measuredCalls) + " of " + fmtInt(totalCalls) + " calls measured";
    } else if (totalCalls > 0) {
      document.getElementById("savings-bytes").textContent = "Unmeasured";
      document.getElementById("savings-bytes-sub").textContent =
        "No byte-measured calls in window";
      document.getElementById("savings-tokens").textContent = "—";
      document.getElementById("savings-tokens-sub").textContent =
        "Savings are never fabricated";
      document.getElementById("savings-reduction").textContent = "—";
      document.getElementById("savings-reduction-sub").textContent =
        "0 of " + fmtInt(totalCalls) + " calls measured";
    } else {
      document.getElementById("savings-bytes").textContent = "—";
      document.getElementById("savings-bytes-sub").textContent =
        "No invocations in window";
      document.getElementById("savings-tokens").textContent = "—";
      document.getElementById("savings-tokens-sub").textContent =
        "Estimated from measured bytes";
      document.getElementById("savings-reduction").textContent = "—";
      document.getElementById("savings-reduction-sub").textContent =
        "0 calls in window";
    }

    document.getElementById("savings-health").textContent =
      totalCalls > 0 ? fmtDuration(medianMs) + " median" : "—";
    document.getElementById("savings-health-sub").textContent =
      totalCalls > 0
        ? errorRatePct.toFixed(1) + "% error rate"
        : "Error rate & median latency";

    const agentsBody = document.getElementById("savings-agents-body");
    agentsBody.textContent = "";
    const byAgent = s.byAgent || [];
    if (byAgent.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 9;
      td.className = "empty-state";
      td.textContent = "No recorded invocations in this window.";
      tr.appendChild(td);
      agentsBody.appendChild(tr);
    } else {
      byAgent.forEach((a) => {
        const tr = document.createElement("tr");
        const measured = Number(a.measuredCalls || 0);

        const tdAgent = document.createElement("td");
        tdAgent.className = "cmd-badge";
        tdAgent.textContent = a.agent;
        tr.appendChild(tdAgent);

        const cells = [
          fmtInt(a.calls),
          fmtInt(measured),
          measured ? fmtBytes(a.rawBytes) : "—",
          measured ? fmtBytes(a.emittedBytes) : "—",
          measured ? fmtBytes(a.savedBytes) : "—",
          measured ? "~" + fmtInt(a.estTokensSaved) : "—",
        ];
        cells.forEach((val) => {
          const td = document.createElement("td");
          td.className = "num";
          td.textContent = val;
          tr.appendChild(td);
        });

        tr.appendChild(buildReductionCell(measured, a.reductionPct));

        const tdErr = document.createElement("td");
        const errPct = Number(a.errorRatePct || 0);
        tdErr.className = errPct > 0 ? "num fail-text" : "num";
        tdErr.textContent = errPct.toFixed(1) + "%";
        tr.appendChild(tdErr);

        agentsBody.appendChild(tr);
      });
    }

    const cmdsDetail = document.getElementById("savings-cmds-detail");
    const cmdsBody = document.getElementById("savings-cmds-body");
    cmdsBody.textContent = "";
    const byCmd = s.byCmd || [];
    cmdsDetail.classList.toggle("hidden", byCmd.length === 0);
    byCmd.slice(0, 15).forEach((c) => {
      const tr = document.createElement("tr");
      const measured = Number(c.measuredCalls || 0);

      const tdCmd = document.createElement("td");
      tdCmd.className = "cmd-badge";
      tdCmd.textContent = c.cmd;
      tr.appendChild(tdCmd);

      const cells = [
        fmtInt(c.calls),
        fmtInt(measured),
        measured ? fmtBytes(c.savedBytes) : "—",
        measured ? "~" + fmtInt(c.estTokensSaved) : "—",
      ];
      cells.forEach((val) => {
        const td = document.createElement("td");
        td.className = "num";
        td.textContent = val;
        tr.appendChild(td);
      });

      tr.appendChild(buildReductionCell(measured, c.reductionPct));

      const tdErr = document.createElement("td");
      const errPct = Number(c.errorRatePct || 0);
      tdErr.className = errPct > 0 ? "num fail-text" : "num";
      tdErr.textContent = errPct.toFixed(1) + "%";
      tr.appendChild(tdErr);

      cmdsBody.appendChild(tr);
    });
  }

  function renderChart(report) {
    const wrap = document.getElementById("chart-wrap");
    wrap.textContent = "";
    const daily = report.daily || [];
    if (daily.length === 0) {
      const empty = document.createElement("div");
      empty.className = "empty-state";
      empty.textContent = "No recorded invocations in this window.";
      wrap.appendChild(empty);
      return;
    }

    const width = Math.max(620, daily.length * 36 + 70);
    const height = 210;
    const padL = 56;
    const padR = 16;
    const padT = 16;
    const padB = 34;
    const plotW = width - padL - padR;
    const plotH = height - padT - padB;

    const values = daily.map((d) => Number(d[activeMetric] || 0));
    const maxVal = Math.max(1, ...values);

    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("class", "chart-svg");
    svg.setAttribute("viewBox", "0 0 " + width + " " + height);
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", "Daily " + activeMetric + " chart");

    const ticks = 4;
    for (let i = 0; i <= ticks; i++) {
      const ratio = i / ticks;
      const y = padT + plotH * (1 - ratio);
      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("x1", String(padL));
      line.setAttribute("x2", String(width - padR));
      line.setAttribute("y1", y.toFixed(1));
      line.setAttribute("y2", y.toFixed(1));
      line.setAttribute("class", "chart-grid");
      svg.appendChild(line);

      const label = document.createElementNS(SVG_NS, "text");
      label.setAttribute("x", String(padL - 8));
      label.setAttribute("y", (y + 4).toFixed(1));
      label.setAttribute("text-anchor", "end");
      label.setAttribute("class", "chart-axis");
      const val = Math.round(maxVal * ratio);
      label.textContent =
        activeMetric === "rawBytes" ? fmtBytes(val) : fmtCompact(val);
      svg.appendChild(label);
    }

    const step = plotW / daily.length;
    const barW = Math.max(6, Math.min(32, step * 0.68));
    const labelEvery = Math.max(1, Math.ceil(daily.length / 10));

    daily.forEach((d, idx) => {
      const val = Number(d[activeMetric] || 0);
      const barH = Math.max(val > 0 ? 2 : 0, (val / maxVal) * plotH);
      const x = padL + idx * step + (step - barW) / 2;
      const y = padT + plotH - barH;

      const rect = document.createElementNS(SVG_NS, "rect");
      rect.setAttribute("x", x.toFixed(1));
      rect.setAttribute("y", y.toFixed(1));
      rect.setAttribute("width", barW.toFixed(1));
      rect.setAttribute("height", barH.toFixed(1));
      rect.setAttribute("rx", "3");
      rect.setAttribute("class", "chart-bar");

      const title = document.createElementNS(SVG_NS, "title");
      title.textContent =
        d.date +
        ": " +
        fmtInt(d.calls) +
        " calls, " +
        fmtInt(d.failures) +
        " failures, " +
        fmtInt(d.truncatedChars) +
        " paged-out chars, " +
        fmtInt(d.outChars) +
        " output chars, " +
        fmtBytes(d.rawBytes) +
        " raw run bytes";
      rect.appendChild(title);
      svg.appendChild(rect);

      if (idx % labelEvery === 0 || idx === daily.length - 1) {
        const xLabel = document.createElementNS(SVG_NS, "text");
        xLabel.setAttribute("x", (x + barW / 2).toFixed(1));
        xLabel.setAttribute("y", String(height - 10));
        xLabel.setAttribute("text-anchor", "middle");
        xLabel.setAttribute("class", "chart-axis");
        xLabel.textContent = d.date.slice(5);
        svg.appendChild(xLabel);
      }
    });

    wrap.appendChild(svg);
  }

  function renderAgents(report) {
    const mcp = document.getElementById("mcp-body");
    mcp.textContent = "";
    const body = document.getElementById("agents-body");
    body.textContent = "";
    for (const [agent, data] of Object.entries(report.agents || {})) {
      if (data.mcpCalls) {
        const row = mcp.insertRow();
        row.insertCell().textContent = agent;
        const keys = ["ok", "noMatches", "partial", "errors", "unchanged", "changed", "suppressed", "duplicates", "symbolItems", "autoOutlines"];
        for (const value of [data.mcpCalls, ...keys.map(key => data.batch?.[key])]) {
          const cell = row.insertCell();
          cell.className = "num";
          cell.textContent = value == null ? "—" : fmtInt(value);
        }
      }
      const outcomes = data.outcomes || {};
      if (!data.measured && !Object.keys(outcomes).length) continue;
      const passes = Object.entries(outcomes)
        .filter(([name]) => name.startsWith("pass_"))
        .map(([name, count]) => name.slice(5) + " " + fmtInt(count));
      const values = [
        agent, fmtInt(data.measured),
        ...[data.rawBytes, data.outBytes, data.savedBytes].map(value => data.measured ? fmtInt(value) : "—"),
        byteChange(data.rawBytes, data.outBytes),
        fmtInt(outcomes.rewrite || 0), fmtInt(outcomes.redirect || 0),
        fmtInt(outcomes.already_bykit || 0), passes.join(" · ") || "—",
      ];
      const row = body.insertRow();
      values.forEach((value, index) => {
        const cell = row.insertCell();
        if (index > 0 && index < values.length - 1) cell.className = "num";
        cell.textContent = value;
      });
    }
    document.getElementById("mcp-panel").classList.toggle("hidden", !mcp.rows.length);
    document.getElementById("agents-panel").classList.toggle("hidden", !body.rows.length);
  }

  function renderCommands(report) {
    const body = document.getElementById("commands-body");
    body.textContent = "";
    const commands = report.commands || [];
    if (commands.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 8;
      td.className = "empty-state";
      td.textContent = "No command data yet.";
      tr.appendChild(td);
      body.appendChild(tr);
      return;
    }

    commands.forEach((c) => {
      const tr = document.createElement("tr");

      const tdCmd = document.createElement("td");
      tdCmd.className = "cmd-badge";
      tdCmd.textContent = c.cmd;
      tr.appendChild(tdCmd);

      const tdCalls = document.createElement("td");
      tdCalls.className = "num";
      tdCalls.textContent = fmtInt(c.calls);
      tr.appendChild(tdCalls);

      const tdFail = document.createElement("td");
      tdFail.className = c.failures > 0 ? "num fail-text" : "num";
      tdFail.textContent = fmtInt(c.failures);
      tr.appendChild(tdFail);

      const tdOut = document.createElement("td");
      tdOut.className = "num";
      tdOut.textContent = fmtInt(c.outChars);
      tr.appendChild(tdOut);

      const tdTrunc = document.createElement("td");
      tdTrunc.className = "num";
      tdTrunc.textContent = fmtInt(c.truncatedChars);
      tr.appendChild(tdTrunc);

      const tdMed = document.createElement("td");
      tdMed.className = "num";
      tdMed.textContent = fmtInt(c.medianMs);
      tr.appendChild(tdMed);

      const tdTot = document.createElement("td");
      tdTot.className = "num";
      tdTot.textContent = fmtInt(c.totalMs);
      tr.appendChild(tdTot);

      const tdReasons = document.createElement("td");
      const entries = Object.entries(c.reasons || {}).sort((a, b) => b[1] - a[1]);
      if (entries.length === 0) {
        tdReasons.textContent = "—";
      } else {
        entries.slice(0, 3).forEach(([name, count]) => {
          const span = document.createElement("span");
          span.className = "reason-tag";
          span.textContent = name + " " + count;
          tdReasons.appendChild(span);
        });
      }
      tr.appendChild(tdReasons);

      body.appendChild(tr);
    });
  }

  function renderReasons(report) {
    const list = document.getElementById("reasons-list");
    list.textContent = "";
    const reasons = report.reasons || [];
    if (reasons.length === 0) {
      const empty = document.createElement("div");
      empty.className = "empty-state";
      empty.textContent = "No failures recorded in this window.";
      list.appendChild(empty);
      return;
    }

    reasons.forEach((r) => {
      const row = document.createElement("div");
      row.className = "reason-row";

      const meta = document.createElement("div");
      meta.className = "reason-meta";

      const name = document.createElement("span");
      name.className = "reason-name";
      name.textContent = r.reason;
      meta.appendChild(name);

      const cmds = document.createElement("span");
      cmds.className = "reason-cmds";
      cmds.textContent = Object.entries(r.commands || {})
        .sort((a, b) => b[1] - a[1])
        .map(([k, v]) => k + " (" + v + ")")
        .join(" · ");
      meta.appendChild(cmds);

      const count = document.createElement("span");
      count.className = "reason-count";
      count.textContent = fmtInt(r.count);

      row.appendChild(meta);
      row.appendChild(count);
      list.appendChild(row);
    });
  }

  function renderRecentFailures(report) {
    const body = document.getElementById("recent-body");
    body.textContent = "";
    const items = report.recentFailures || [];
    if (items.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 5;
      td.className = "empty-state";
      td.textContent = "No recent failures.";
      tr.appendChild(td);
      body.appendChild(tr);
      return;
    }

    items.forEach((f) => {
      const tr = document.createElement("tr");

      const tdDate = document.createElement("td");
      tdDate.className = "num";
      tdDate.textContent = f.date;
      tr.appendChild(tdDate);

      const tdCmd = document.createElement("td");
      tdCmd.className = "cmd-badge";
      tdCmd.textContent = f.cmd;
      tr.appendChild(tdCmd);

      const tdExit = document.createElement("td");
      tdExit.className = "num fail-text";
      tdExit.textContent = String(f.exit);
      tr.appendChild(tdExit);

      const tdReason = document.createElement("td");
      const tag = document.createElement("span");
      tag.className = "reason-tag";
      tag.textContent = f.reason;
      tdReason.appendChild(tag);
      tr.appendChild(tdReason);

      const tdMs = document.createElement("td");
      tdMs.className = "num";
      tdMs.textContent = fmtInt(f.ms);
      tr.appendChild(tdMs);

      body.appendChild(tr);
    });
  }

  function loadEstimatorPrefs() {
    const presetEl = document.getElementById("est-preset");
    const cptEl = document.getElementById("est-cpt");
    const priceEl = document.getElementById("est-price");
    try {
      const raw = window.localStorage.getItem(EST_KEY);
      if (raw) {
        const saved = JSON.parse(raw);
        if (saved.preset) presetEl.value = saved.preset;
        if (Number(saved.cpt) > 0) cptEl.value = String(saved.cpt);
        if (Number(saved.price) >= 0) priceEl.value = String(saved.price);
      }
    } catch (_) {}
  }

  function saveEstimatorPrefs() {
    const presetEl = document.getElementById("est-preset");
    const cptEl = document.getElementById("est-cpt");
    const priceEl = document.getElementById("est-price");
    try {
      window.localStorage.setItem(
        EST_KEY,
        JSON.stringify({
          preset: presetEl.value,
          cpt: Number(cptEl.value),
          price: Number(priceEl.value),
        })
      );
    } catch (_) {}
  }

  function updateEstimate() {
    const cpt = Math.max(0.5, Number(document.getElementById("est-cpt").value) || 4.0);
    const price = Math.max(0, Number(document.getElementById("est-price").value) || 0);
    const truncated = Number(
      (lastReport && lastReport.totals && lastReport.totals.truncatedChars) || 0
    );
    const tokens = truncated / cpt;
    const cost = (tokens / 1_000_000) * price;

    document.getElementById("est-tokens").textContent =
      "~" + fmtCompact(Math.round(tokens)) + " tokens";
    document.getElementById("est-cost").textContent =
      "Estimate: ~$" + cost.toFixed(cost >= 1 ? 2 : 4) + " at $" + price.toFixed(2) + "/1M";
  }

  async function fetchReport(sinceOverride) {
    if (!token) {
      setError(
        "Missing session token. Open the exact URL printed by `bykit stats --ui` (including #t=...)."
      );
      return;
    }
    const pill = document.getElementById("status-pill");
    pill.textContent = "Loading…";
    pill.className = "pill";

    const url = sinceOverride
      ? "/api/stats?since=" + encodeURIComponent(sinceOverride)
      : "/api/stats";
    try {
      const res = await fetch(url, {
        method: "GET",
        headers: { "X-Bykit-Token": token },
        cache: "no-store",
      });
      if (res.status === 403) {
        setError(
          "Session token rejected (403). Re-open the URL printed by `bykit stats --ui`."
        );
        return;
      }
      if (!res.ok) {
        const text = await res.text();
        setError("Failed to load stats (" + res.status + "): " + text);
        return;
      }
      const data = await res.json();
      lastReport = data;
      document.getElementById("audit-panel").hidden = data.auditEnabled !== true;
      activeSince = data.since || "all";
      setError("");
      setActiveRangeButton(data.since);
      renderKpis(data);
      renderSavings(data);
      renderAgents(data);
      renderChart(data);
      renderCommands(data);
      renderReasons(data);
      renderRecentFailures(data);
      updateEstimate();

      pill.textContent = "Live";
      pill.className = "pill pill-ok";
      const updated = new Date((data.generatedAt || 0) * 1000);
      document.getElementById("updated-at").textContent =
        "Updated " + updated.toLocaleTimeString();
    } catch (err) {
      setError("Could not reach local dashboard server: " + String(err));
    }
  }

  function reduction(raw, printed) {
    if (!raw) return printed ? "+" + fmtBytes(printed) : "—";
    const change = 100 * (raw - printed) / raw;
    return change.toFixed(1) + "%";
  }

  async function checkSessions() {
    const button = document.getElementById("audit-btn");
    const status = document.getElementById("audit-status");
    const results = document.getElementById("audit-results");
    results.classList.add("hidden");
    button.disabled = true;
    status.textContent = "Checking local session records…";
    try {
      const response = await fetch("/api/audit", {
        headers: { "X-Bykit-Token": token }, cache: "no-store",
      });
      if (!response.ok) throw new Error("HTTP " + response.status);
      const data = await response.json();
      const exclude = document.getElementById("audit-exclude");
      const previous = exclude.value;
      exclude.replaceChildren(new Option("Include all folders", ""));
      for (const { folder, hash } of data.projects) {
        exclude.add(new Option(folder ? folder + " · " + hash : hash, hash));
      }
      if (data.projects.some(p => p.hash === previous)) exclude.value = previous;
      exclude.onchange = () => renderAudit({
        ...data,
        projects: data.projects.filter(p => p.hash !== exclude.value),
        turns: data.turns.filter(t => t.hash !== exclude.value),
      });
      exclude.onchange();
      results.classList.toggle("hidden", !data.projects.length);
    } catch (error) {
      status.textContent = "Session check failed. " + error.message;
    } finally {
      button.disabled = false;
    }
  }

  function mcpCounts(t) {
    return t.mcp || {
      calls: t.batches || 0,
      laterPages: t.laterPages || 0,
      matched: t.matched || 0,
      transcriptFull: t.transcriptFull || 0,
      transcriptPartial: t.transcriptPartial || 0,
    };
  }

  function directCounts(t) {
    return t.direct || {
      calls: 0,
      laterPages: 0,
      matched: 0,
      transcriptFull: 0,
      transcriptPartial: 0,
    };
  }

  function shortToolName(name) {
    return name.startsWith("bykit_") ? name.slice(6) : name;
  }

  function renderAudit(data) {
      const status = document.getElementById("audit-status");
      const body = document.getElementById("audit-rows");
      body.replaceChildren();
      const total = {
        calls: 0, batches: 0, batchMatched: 0, directCalls: 0, directMatched: 0,
        matched: 0, transcriptFull: 0, transcriptPartial: 0,
        raw: 0, printed: 0, measured: 0, runs: 0,
      };
      const byTool = new Map();
      data.projects.sort((a, b) => mcpCounts(b.totals).calls - mcpCounts(a.totals).calls || b.totals.runs - a.totals.runs);
      for (const { folder, hash, totals: t } of data.projects) {
        const m = mcpCounts(t);
        const d = directCounts(t);
        total.calls += m.calls;
        total.batches += t.batches;
        total.batchMatched += t.matched;
        total.directCalls += d.calls;
        total.directMatched += d.matched;
        total.matched += m.matched;
        total.transcriptFull += m.transcriptFull;
        total.transcriptPartial += m.transcriptPartial;
        total.raw += t.raw;
        total.printed += t.printed;
        total.measured += t.measured;
        total.runs += t.runs;
        for (const [tool, counts] of Object.entries(t.tools || {})) {
          const acc = byTool.get(tool) || { calls: 0, laterPages: 0, matched: 0, transcriptFull: 0, transcriptPartial: 0 };
          acc.calls += counts.calls;
          acc.laterPages += counts.laterPages;
          acc.matched += counts.matched;
          acc.transcriptFull += counts.transcriptFull;
          acc.transcriptPartial += counts.transcriptPartial;
          byTool.set(tool, acc);
        }
        const row = body.insertRow();
        row.insertCell().textContent = folder ? folder + " · " + hash : hash;
        const cells = [
          [fmtInt(m.calls), true],
          [fmtInt(t.batches) + " / " + fmtInt(d.calls), true],
          [fmtInt(m.matched), true],
          [fmtInt(m.transcriptFull), true],
          [fmtInt(m.transcriptPartial), true],
          [fmtInt(m.matched - m.transcriptFull - m.transcriptPartial), true],
          [fmtInt(m.laterPages), true],
          [Object.entries(t.agents).map(([agent, count]) => agent + " " + fmtInt(count)).join(", ") || "—", false],
          [fmtInt(t.measured) + " / " + fmtInt(t.runs), true],
          [t.measured ? fmtBytes(t.raw) : "—", true],
          [t.measured ? fmtBytes(t.printed) : "—", true],
          [reduction(t.raw, t.printed), true],
        ];
        for (const [value, numeric] of cells) {
          const cell = row.insertCell();
          if (numeric) cell.className = "num";
          cell.textContent = value;
        }
      }
      status.textContent = "Bykit " + data.version + " · " + new Date(data.generatedAt * 1000).toLocaleString() +
        " · " + (data.files ? fmtInt(data.files) + " session files" : "No recent Codex files found") +
        (data.partial ? " · Incomplete scan. Some records could not be read." : "");
      if (!data.projects.length && !document.getElementById("audit-exclude").value) {
        status.textContent += " · No run or read-only MCP calls recorded.";
        return;
      }
      const toolBody = document.getElementById("audit-tool-rows");
      toolBody.replaceChildren();
      const toolEntries = Array.from(byTool.entries())
        .sort((a, b) => b[1].calls - a[1].calls || a[0].localeCompare(b[0]));
      document.getElementById("audit-tools").hidden = !toolEntries.length;
      for (const [tool, counts] of toolEntries) {
        const row = toolBody.insertRow();
        row.insertCell().textContent = tool;
        for (const value of [
          fmtInt(counts.calls),
          fmtInt(counts.matched),
          fmtInt(counts.transcriptFull),
          fmtInt(counts.transcriptPartial),
          fmtInt(counts.matched - counts.transcriptFull - counts.transcriptPartial),
          fmtInt(counts.laterPages),
        ]) {
          const cell = row.insertCell();
          cell.className = "num";
          cell.textContent = value;
        }
      }
      const turns = document.getElementById("audit-turns");
      turns.replaceChildren();
      document.getElementById("audit-detail").hidden = !data.turns.length;
      for (const turn of data.turns.sort((a, b) => b.last - a.last)) {
        const row = turns.insertRow();
        const turnCount = turn.mcpCount !== undefined ? turn.mcpCount : turn.count;
        const turnLater = turn.mcpLater !== undefined ? turn.mcpLater : turn.later;
        const turnDirect = turn.directCount !== undefined ? turn.directCount : 0;
        const turnTools = Object.entries(turn.tools || {})
          .map(([tool, count]) => shortToolName(tool) + " " + fmtInt(count))
          .join(", ") || "—";
        const turnCells = [
          [new Date(turn.last * 1000).toLocaleString(), false],
          [turn.folder || "—", false],
          [turn.id, false],
          [fmtInt(turnCount), true],
          [fmtInt(turn.count) + " / " + fmtInt(turnDirect), true],
          [turnTools, false],
          [fmtInt(turnLater), true],
        ];
        for (const [value, numeric] of turnCells) {
          const cell = row.insertCell();
          if (numeric) cell.className = "num";
          cell.textContent = value;
        }
      }
      document.getElementById("audit-summary").textContent =
        fmtInt(total.matched) + " of " + fmtInt(total.calls) + " MCP calls matched across " +
        fmtInt(data.turns.length) + " Codex turns (" +
        fmtInt(total.batchMatched) + "/" + fmtInt(total.batches) + " batches · " +
        fmtInt(total.directMatched) + "/" + fmtInt(total.directCalls) + " direct) · " +
        fmtInt(total.calls - total.matched) + " unmatched · " +
        fmtInt(total.transcriptFull) + " full · " + fmtInt(total.transcriptPartial) + " partial · " +
        fmtInt(total.matched - total.transcriptFull - total.transcriptPartial) + " unverified · " +
        (total.measured ? fmtInt(total.measured) + " measured runs · " + fmtBytes(total.raw) + " raw · " +
          fmtBytes(total.printed) + " printed · " + reduction(total.raw, total.printed) + " reduction" : "No measured runs");
  }

  function wireEvents() {
    document.getElementById("audit-btn").addEventListener("click", checkSessions);
    document.querySelectorAll(".range-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        const since = btn.dataset.since;
        activeSince = since;
        setActiveRangeButton(since === "all" ? null : since);
        fetchReport(since);
      });
    });

    document.querySelectorAll(".metric-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        activeMetric = btn.dataset.metric;
        document.querySelectorAll(".metric-btn").forEach((b) => {
          b.classList.toggle("active", b === btn);
        });
        if (lastReport) renderChart(lastReport);
      });
    });

    document.getElementById("refresh-btn").addEventListener("click", () => {
      fetchReport(activeSince);
    });

    const presetEl = document.getElementById("est-preset");
    const cptEl = document.getElementById("est-cpt");
    const priceEl = document.getElementById("est-price");

    presetEl.addEventListener("change", () => {
      const p = PRESETS[presetEl.value];
      if (p) {
        cptEl.value = String(p.cpt);
        priceEl.value = String(p.price);
      }
      saveEstimatorPrefs();
      updateEstimate();
    });

    [cptEl, priceEl].forEach((input) => {
      input.addEventListener("input", () => {
        presetEl.value = "custom";
        saveEstimatorPrefs();
        updateEstimate();
      });
    });
  }

  loadEstimatorPrefs();
  wireEvents();
  fetchReport(null);
})();
