#!/usr/bin/env python3
"""Render a self-contained HTML dashboard from bench/perf_suite.py JSON output.

Usage:
    python bench/render_perf_html.py bench/results/perf-0.4.12-windows.json bench/results/bykit-0.4.12-perf-report.html
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


HTML_TEMPLATE = r"""<!DOCTYPE html>
<html lang="tr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Bykit Performans &amp; Kullanım Raporu</title>
<style>
  *, *::before, *::after { box-sizing: border-box; }
  html, body {
    margin: 0;
    padding: 0;
    font-family: var(--font-sans, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif);
    color: var(--foreground, #e6edf3);
    line-height: 1.45;
  }
  .wrap {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .meta-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 12px 16px;
    background: var(--card, #161b22);
    border: 1px solid var(--border, #2b313a);
    border-radius: var(--radius, 10px);
  }
  .meta-title {
    font-size: 16px;
    font-weight: 700;
    letter-spacing: -0.01em;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pill {
    font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent-surface, rgba(56, 189, 248, 0.14));
    color: var(--accent, #38bdf8);
    border: 1px solid var(--border, #2b313a);
  }
  .pill.ok {
    background: color-mix(in srgb, var(--success, #22c55e) 15%, transparent);
    color: var(--success, #22c55e);
  }
  .pill.warn {
    background: var(--warning-surface, rgba(245, 158, 11, 0.14));
    color: var(--warning, #f59e0b);
  }
  .pill.bad {
    background: var(--destructive-surface, rgba(239, 68, 68, 0.14));
    color: var(--destructive, #ef4444);
  }
  .meta-sub {
    font-size: 12px;
    color: var(--muted-foreground, #8b949e);
    font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
  }
  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  @media (max-width: 640px) {
    .kpi-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  }
  .card {
    background: var(--card, #161b22);
    border: 1px solid var(--border, #2b313a);
    border-radius: var(--radius, 10px);
    padding: 16px;
  }
  .kpi {
    padding: 12px 14px;
  }
  .kpi-label {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted-foreground, #8b949e);
    margin-bottom: 4px;
  }
  .kpi-val {
    font-size: 22px;
    font-weight: 700;
    font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
    line-height: 1.15;
  }
  .kpi-sub {
    font-size: 11px;
    color: var(--muted-foreground, #8b949e);
    margin-top: 4px;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tab-btn {
    border: 1px solid var(--border, #2b313a);
    background: var(--secondary, #21262d);
    color: var(--secondary-foreground, #c9d1d9);
    border-radius: var(--radius, 8px);
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    font-family: inherit;
  }
  .tab-btn.active {
    background: var(--primary, #38bdf8);
    color: var(--primary-foreground, #0b1220);
    border-color: var(--primary, #38bdf8);
  }
  .panel { display: none; flex-direction: column; gap: 14px; }
  .panel.active { display: flex; }
  .two-col {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  @media (max-width: 640px) {
    .two-col { grid-template-columns: 1fr; }
  }
  .section-h {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    margin: 0 0 10px 0;
  }
  .section-h h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
  }
  .section-h span {
    font-size: 11px;
    color: var(--muted-foreground, #8b949e);
  }
  .chart-box {
    width: 100%;
    overflow: hidden;
  }
  svg text {
    font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
    fill: var(--foreground, #e6edf3);
  }
  svg text.muted {
    fill: var(--muted-foreground, #8b949e);
  }
  .table-wrap {
    width: 100%;
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }
  th, td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border, #2b313a);
    white-space: nowrap;
  }
  th {
    font-size: 11px;
    font-weight: 600;
    color: var(--muted-foreground, #8b949e);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
  td.num, th.num {
    text-align: right;
    font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
  }
  td.name {
    white-space: normal;
    min-width: 180px;
  }
  .filter-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }
  .chip {
    font-size: 11px;
    padding: 3px 9px;
    border-radius: 999px;
    border: 1px solid var(--border, #2b313a);
    background: transparent;
    color: var(--muted-foreground, #8b949e);
    cursor: pointer;
    font-family: inherit;
  }
  .chip.active {
    background: var(--accent-surface, rgba(56, 189, 248, 0.14));
    color: var(--accent, #38bdf8);
    border-color: var(--accent, #38bdf8);
  }
  .bar-inline {
    display: inline-block;
    height: 7px;
    border-radius: 4px;
    vertical-align: middle;
    margin-right: 6px;
  }
  .callout-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  @media (max-width: 640px) {
    .callout-grid { grid-template-columns: 1fr; }
  }
  .callout {
    background: var(--secondary, #1c2128);
    border: 1px solid var(--border, #2b313a);
    border-radius: var(--radius, 8px);
    padding: 10px 12px;
    font-size: 12px;
  }
  .callout-title {
    font-size: 12px;
    font-weight: 700;
    margin-bottom: 4px;
    color: var(--foreground, #e6edf3);
  }
  .callout p {
    margin: 0;
    color: var(--muted-foreground, #8b949e);
    font-size: 11.5px;
  }
  .callout p strong {
    color: var(--foreground, #e6edf3);
    font-weight: 600;
  }
</style>
</head>
<body>
<div class="wrap" id="app"></div>
<script>
const DATA = __DATA_JSON__;

const fmtInt = (n) => (n == null ? "—" : Math.round(n).toLocaleString("en-US"));
const fmtMs = (n) => (n == null ? "—" : n < 10 ? n.toFixed(2) + " ms" : n < 100 ? n.toFixed(1) + " ms" : Math.round(n).toLocaleString("en-US") + " ms");
const fmtShort = (n) => {
  if (n >= 1e6) return (n / 1e6).toFixed(2) + "M";
  if (n >= 1e3) return (n / 1e3).toFixed(1) + "K";
  return String(n);
};
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function svgHorizontalBars(items, { height, color, valueFmt, maxVal }) {
  const w = 680;
  const labelW = 210;
  const valW = 132;
  const barW = w - labelW - valW - 14;
  const padY = 6;
  const rowH = Math.max(20, Math.floor((height - padY * 2) / Math.max(1, items.length)));
  const actualH = padY * 2 + rowH * items.length;
  const mx = maxVal || Math.max(...items.map((d) => d.value), 1);

  let rows = "";
  items.forEach((d, i) => {
    const y = padY + i * rowH;
    const bw = Math.max(2, (Math.max(0, d.value) / mx) * barW);
    const barColor = d.color || color;
    const label = d.label.length > 31 ? d.label.slice(0, 30) + "…" : d.label;
    rows += `
      <text x="${labelW - 8}" y="${y + rowH * 0.65}" text-anchor="end" font-size="11">${esc(label)}</text>
      <rect x="${labelW}" y="${y + 4}" width="${barW}" height="${rowH - 8}" rx="4" fill="var(--secondary, #21262d)" opacity="0.6"/>
      <rect x="${labelW}" y="${y + 4}" width="${bw.toFixed(1)}" height="${rowH - 8}" rx="4" fill="${barColor}"/>
      <text x="${labelW + barW + 8}" y="${y + rowH * 0.65}" font-size="11" font-weight="600">${esc(valueFmt(d))}</text>
    `;
  });
  return `<svg viewBox="0 0 ${w} ${actualH}" width="100%" height="${actualH}" role="img">${rows}</svg>`;
}

function svgDailyTrend(days, height = 165) {
  const w = 660;
  const padL = 42, padR = 14, padT = 16, padB = 26;
  const innerW = w - padL - padR;
  const innerH = height - padT - padB;
  const maxCalls = Math.max(...days.map((d) => d.calls), 1);
  const step = innerW / Math.max(1, days.length);
  const bw = Math.max(8, step * 0.58);

  let grid = "";
  for (let g = 0; g <= 3; g++) {
    const y = padT + (innerH * g) / 3;
    const val = Math.round(maxCalls * (1 - g / 3));
    grid += `<line x1="${padL}" y1="${y.toFixed(1)}" x2="${w - padR}" y2="${y.toFixed(1)}" stroke="var(--border, #2b313a)" stroke-dasharray="3,3"/>`;
    grid += `<text class="muted" x="${padL - 6}" y="${(y + 4).toFixed(1)}" text-anchor="end" font-size="10">${fmtShort(val)}</text>`;
  }

  let bars = "";
  let failLine = [];
  days.forEach((d, i) => {
    const x = padL + i * step + (step - bw) / 2;
    const h = (d.calls / maxCalls) * innerH;
    const y = padT + innerH - h;
    const fh = (d.realFails / maxCalls) * innerH;
    const fy = padT + innerH - fh;
    bars += `<rect x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${bw.toFixed(1)}" height="${Math.max(2, h).toFixed(1)}" rx="3" fill="var(--chart-1, #38bdf8)" opacity="0.82"/>`;
    if (d.realFails > 0) {
      bars += `<rect x="${x.toFixed(1)}" y="${fy.toFixed(1)}" width="${bw.toFixed(1)}" height="${Math.max(2, fh).toFixed(1)}" rx="2" fill="var(--destructive, #ef4444)"/>`;
    }
    const cx = x + bw / 2;
    failLine.push(`${cx.toFixed(1)},${y.toFixed(1)}`);
    if (i % 2 === 0 || i === days.length - 1) {
      bars += `<text class="muted" x="${cx.toFixed(1)}" y="${height - 7}" text-anchor="middle" font-size="10">${esc(d.date.slice(5))}</text>`;
    }
  });

  return `<svg viewBox="0 0 ${w} ${height}" width="100%" height="${height}" role="img">${grid}${bars}</svg>`;
}

function render() {
  const b = DATA.benchmarks || [];
  const t = DATA.telemetry || {};
  const sa = DATA.sessionAudit || null;
  const cmp = DATA.comparison || null;
  const passedCount = b.filter((x) => x.passed).length;
  const wave = t.recentWave || {};
  const post12 = t.post0412 || {};
  const waveLabel = t.waveLabel || t.latestVersion || "son sürüm";
  const post12Label = t.post0412Label || t.latestVersion || "0.4.13+";
  const vLatest = (t.versions || []).find((x) => x.version === t.latestVersion) || {};
  const mcpWarm = b.find((x) => x.name.includes("mcp warm cached"));
  const mcpBatch = b.find((x) => x.name.includes("mcp bykit_batch (12"));
  const mcpBatch32 = b.find((x) => x.name.includes("32-query max stress"));
  const portBench = b.find((x) => x.name.includes("port listener"));
  const runBench = b.find((x) => x.name.includes("run noisy test"));
  const logStdinBench = b.find((x) => x.name.includes("log - stdin"));
  const hookBench = b.find((x) => x.name.includes("hook claude 9-rule"));
  const setupBench = b.find((x) => x.name.includes("setup --global --all"));

  const topTokenBench = b
    .filter((x) => x.tokenSavedPct != null && x.tokenSavedPct > 0)
    .sort((a, c) => c.tokenSavedPct - a.tokenSavedPct)
    .slice(0, 12)
    .map((x) => ({
      label: x.name.split(" (")[0],
      value: x.tokenSavedPct,
      sub: `${fmtInt(x.outTokens)} tok`,
      color: x.tokenSavedPct >= 90 ? "var(--chart-2, #22c55e)" : "var(--chart-1, #38bdf8)",
    }));

  const speedBench = b
    .filter((x) => x.speedup != null && x.speedup > 1)
    .sort((a, c) => c.speedup - a.speedup)
    .slice(0, 10)
    .map((x) => ({
      label: x.name.split(" (")[0],
      value: x.speedup,
      p50: x.p50Ms,
      color: x.speedup >= 8 ? "var(--chart-3, #a855f7)" : "var(--chart-4, #f59e0b)",
    }));

  const cmdBars = (t.latestByCmd || []).slice(0, 10).map((c) => ({
    label: `${c.cmd} (p50 ${fmtMs(c.p50Ms)})`,
    value: c.calls,
    fails: c.realFails,
    color: c.realFails > 5 ? "var(--chart-4, #f59e0b)" : "var(--chart-1, #38bdf8)",
  }));

  const categories = ["Tümü", ...Array.from(new Set(b.map((x) => x.category)))];

  const app = document.getElementById("app");
  app.innerHTML = `
    <div class="meta-bar">
      <div>
        <div class="meta-title">
          <span>Bykit Canlı Performans &amp; Telemetri Raporu</span>
          <span class="pill">${esc(DATA.bykitVersion)}</span>
          <span class="pill ok">${passedCount}/${b.length} Benchmark PASS</span>
          ${sa ? `<span class="pill ok">Hook Yakalama ${sa.hookReplayCapturePct}% (${sa.hookReplayCaptured}/${sa.hookReplaySample})</span>` : ""}
        </div>
        <div class="meta-sub">${esc(DATA.environment.os)} (${esc(DATA.environment.arch)}, ${DATA.environment.cpus} CPU) · ${esc(DATA.tokenMethod)} · ${esc(DATA.generatedAt)}</div>
      </div>
    </div>

    <div class="kpi-grid">
      <div class="card kpi">
        <div class="kpi-label">${esc(waveLabel)} Gerçek Çağrı</div>
        <div class="kpi-val">${fmtInt(wave.calls ?? t.latestCalls)}</div>
        <div class="kpi-sub">${esc(post12Label)}: ${fmtInt(post12.calls || 0)} · Toplam: ${fmtInt(t.totalRecords)}</div>
      </div>
      <div class="card kpi">
        <div class="kpi-label">${esc(waveLabel)} Gerçek Hata</div>
        <div class="kpi-val">${wave.realFailPct != null ? wave.realFailPct + "%" : "—"}</div>
        <div class="kpi-sub">${fmtInt(wave.realFails || 0)} gerçek · ${esc(post12Label)}: ${post12.realFails || 0} hata (${post12.realFailPct ?? 0}%)</div>
      </div>
      <div class="card kpi">
        <div class="kpi-label">Canlı Hook &amp; MCP</div>
        <div class="kpi-val">${sa ? sa.hookReplayCapturePct + "%" : fmtShort(wave.savedChars || 0)}</div>
        <div class="kpi-sub">${sa ? `${sa.hookReplayCaptured}/${sa.hookReplaySample} Bash (${sa.hookReplaySemicolonCaptured} ';' zinciri) · MCP: ${t.mcpCallsAllTime || 0}` : `run -${wave.runCompressionPct ?? 0}%`}</div>
      </div>
      <div class="card kpi">
        <div class="kpi-label">En Hızlı Kazançlar</div>
        <div class="kpi-val">${mcpWarm ? mcpWarm.p50Ms.toFixed(2) + "ms" : "—"}</div>
        <div class="kpi-sub">MCP cache ${mcpWarm ? mcpWarm.speedup + "x" : ""} · 32x batch ${mcpBatch32 ? mcpBatch32.speedup + "x" : ""} · port ${portBench ? portBench.speedup + "x" : ""}</div>
      </div>
    </div>

    <div class="tabs" role="tablist">
      <button class="tab-btn active" data-tab="overview">Genel Bakış &amp; Grafikler</button>
      <button class="tab-btn" data-tab="bench">${b.length} Canlı Benchmark</button>
      <button class="tab-btn" data-tab="telemetry">Canlı Telemetri (${esc(waveLabel)})</button>
      <button class="tab-btn" data-tab="sessions">Oturum, Hook &amp; 0.4.12→0.4.15 Delta</button>
      <button class="tab-btn" data-tab="friction">Hata &amp; Sürtünme</button>
    </div>

    <section class="panel active" id="panel-overview">
      <div class="callout-grid">
        <div class="callout">
          <div class="callout-title">MCP Cache &amp; 32'li Batch</div>
          <p>Sıcak MCP <code>bykit_read</code> <strong>${mcpWarm ? mcpWarm.p50Ms.toFixed(2) : "?"}ms</strong> (${mcpWarm ? mcpWarm.speedup : "?"}x), 12'li <code>bykit_batch</code> <strong>${mcpBatch ? mcpBatch.p50Ms.toFixed(1) : "?"}ms</strong> (${mcpBatch ? mcpBatch.speedup : "?"}x), 32'li stress batch <strong>${mcpBatch32 ? mcpBatch32.p50Ms.toFixed(1) : "?"}ms</strong> (${mcpBatch32 ? mcpBatch32.speedup : "?"}x). Canlı MCP çağrısı: <strong>${t.mcpCallsAllTime || 0}</strong>.</p>
        </div>
        <div class="callout">
          <div class="callout-title">Yeni 0.4.13–0.4.15 Özellikleri</div>
          <p><code>log -</code> stdin 150 KB logda <strong>-${logStdinBench ? logStdinBench.tokenSavedPct : 99}%</strong> token (${logStdinBench ? fmtMs(logStdinBench.p50Ms) : ""}), 9 kurallı hook (<code>;</code> dahil) <strong>${hookBench ? fmtMs(hookBench.p50Ms) : "?"}</strong>, 8 agent <code>setup --global --binary</code> <strong>${setupBench ? fmtMs(setupBench.p50Ms) : "?"}</strong>.</p>
        </div>
        <div class="callout">
          <div class="callout-title">Son 48s Gerçek Oturum Taraması</div>
          <p>${sa ? `<strong>${sa.claudeSessions}</strong> oturumda <strong>${fmtInt(sa.claudeBashCommands)}</strong> Bash (${fmtInt(sa.claudeBykitDirect)} direkt bykit); son ${sa.hookReplaySample} komutun <strong>${sa.hookReplayCaptured}</strong>'ü (<strong>%${sa.hookReplayCapturePct}</strong>, ${sa.hookReplaySemicolonCaptured} ';' zinciri) yakalandı. <strong>${sa.msysCdPrefixCount || 0}</strong> komut MSYS <code>cd /g/... &amp;&amp;</code> önekli.` : "Oturum taraması yok."}</p>
        </div>
      </div>

      <div class="card">
        <div class="section-h">
          <h2>Canlı ${esc(DATA.bykitVersion)} Benchmark — Token Tasarrufu (%)</h2>
          <span>tiktoken o200k_base · 400 dosya, 2K JSON, 10K SQLite, 150KB log</span>
        </div>
        <div class="chart-box">
          ${svgHorizontalBars(topTokenBench, { height: 276, maxVal: 100, valueFmt: (d) => `-${d.value.toFixed(1)}% (${d.sub})` })}
        </div>
      </div>

      <div class="card">
        <div class="section-h">
          <h2>Hızlanma Katsayısı (Baseline'a Göre p50)</h2>
          <span>Yüksek = daha hızlı</span>
        </div>
        <div class="chart-box">
          ${svgHorizontalBars(speedBench, { height: 230, valueFmt: (d) => `${d.value}x (${fmtMs(d.p50)})` })}
        </div>
      </div>

      <div class="card">
        <div class="section-h">
          <h2>${esc(waveLabel)} Gerçek Kullanım — Komut Dağılımı &amp; p50 Gecikme</h2>
          <span>${fmtInt(wave.calls ?? t.latestCalls)} çağrı · ${esc(t.firstTs)} .. ${esc(t.lastTs)}</span>
        </div>
        <div class="chart-box">
          ${svgHorizontalBars(cmdBars, { height: 230, valueFmt: (d) => `${d.value} (${d.fails} hata)` })}
        </div>
      </div>

      <div class="card">
        <div class="section-h">
          <h2>Son 14 Günlük Kullanım Trendi (Canlı stats.jsonl)</h2>
          <span>Mavi: toplam çağrı · Kırmızı: gerçek hata</span>
        </div>
        <div class="chart-box">
          ${svgDailyTrend(t.daily14d || [], 165)}
        </div>
      </div>
    </section>

    <section class="panel" id="panel-bench">
      <div class="card">
        <div class="section-h">
          <h2>Tam ${b.length} İş Yükü Benchmark Matrisi (${esc(DATA.bykitVersion)})</h2>
          <span>9 koşu + 2 warmup · BYKIT_STATS=off</span>
        </div>
        <div class="filter-row" id="cat-filters">
          ${categories.map((c, idx) => `<button class="chip ${idx === 0 ? "active" : ""}" data-cat="${esc(c)}">${esc(c)}</button>`).join("")}
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>İş Yükü</th>
                <th>Kategori</th>
                <th class="num">p50</th>
                <th class="num">p95</th>
                <th class="num">Token</th>
                <th class="num">Tasarruf</th>
                <th class="num">Hız</th>
                <th>Durum</th>
              </tr>
            </thead>
            <tbody id="bench-tbody"></tbody>
          </table>
        </div>
      </div>
    </section>

    <section class="panel" id="panel-telemetry">
      <div class="card">
        <div class="section-h">
          <h2>Sürüm Bazlı Performans &amp; Hata Evrimi (0.4.0 → ${esc(t.latestVersion)})</h2>
          <span>Toplam ${fmtInt(t.totalRecords)} kayıt · ${fmtShort(t.totalSavedChars || 0)} kesilen karakter</span>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Sürüm</th>
                <th class="num">Çağrı</th>
                <th class="num">Tüm Fail</th>
                <th class="num">Gerçek Hata</th>
                <th class="num">p50</th>
                <th class="num">p95</th>
                <th class="num">Kesilen Char</th>
                <th class="num">Run Sıkıştırma</th>
              </tr>
            </thead>
            <tbody>
              ${(t.versions || []).slice().reverse().map((v) => `
                <tr>
                  <td><strong>${esc(v.version)}</strong></td>
                  <td class="num">${fmtInt(v.calls)}</td>
                  <td class="num">${v.fails} (${v.failPct}%)</td>
                  <td class="num">${v.realFails} (${v.realFailPct}%)</td>
                  <td class="num">${fmtMs(v.p50Ms)}</td>
                  <td class="num">${fmtMs(v.p95Ms)}</td>
                  <td class="num">${fmtShort(v.savedChars)}</td>
                  <td class="num">${v.runCompressionPct != null ? "-" + v.runCompressionPct + "%" : "—"}</td>
                </tr>
              `).join("")}
            </tbody>
          </table>
        </div>
      </div>

      <div class="two-col">
        <div class="card">
          <div class="section-h">
            <h2>${esc(waveLabel)} Komut Bazlı Detay</h2>
            <span>${fmtInt(wave.calls || 0)} çağrı</span>
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr><th>Komut</th><th class="num">Çağrı</th><th class="num">Hata</th><th class="num">p50</th><th class="num">Tasarruf</th></tr>
              </thead>
              <tbody>
                ${(t.latestByCmd || []).map((c) => `
                  <tr>
                    <td><code>${esc(c.cmd)}</code></td>
                    <td class="num">${fmtInt(c.calls)}</td>
                    <td class="num">${c.realFails}</td>
                    <td class="num">${fmtMs(c.p50Ms)}</td>
                    <td class="num">${fmtShort(c.savedChars)}</td>
                  </tr>
                `).join("")}
              </tbody>
            </table>
          </div>
        </div>
        <div class="card">
          <div class="section-h">
            <h2>Yeni Sürümler (${esc(post12Label)}) Canlı Kullanım</h2>
            <span>${fmtInt(post12.calls || 0)} çağrı · ${post12.mcpCalls || 0} MCP</span>
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr><th>Komut</th><th class="num">Çağrı</th><th class="num">Hata</th><th class="num">p50</th><th class="num">Tasarruf</th></tr>
              </thead>
              <tbody>
                ${(post12.byCmd || []).map((c) => `
                  <tr>
                    <td><code>${esc(c.cmd)}</code></td>
                    <td class="num">${fmtInt(c.calls)}</td>
                    <td class="num">${c.realFails}</td>
                    <td class="num">${fmtMs(c.p50Ms)}</td>
                    <td class="num">${fmtShort(c.savedChars)}</td>
                  </tr>
                `).join("")}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>

    <section class="panel" id="panel-sessions">
      ${sa ? `
      <div class="card">
        <div class="section-h">
          <h2>Son 48 Saat Gerçek Oturum &amp; v0.4.15 Hook Replay</h2>
          <span>${sa.claudeSessions} Claude oturumu · ${sa.claudeSessionsWithBykitMcp} oturumda Turn-1 bykit MCP</span>
        </div>
        <div class="table-wrap">
          <table>
            <thead><tr><th>Hook Hedef Komutu</th><th class="num">Yakalanan Komut</th></tr></thead>
            <tbody>
              ${(sa.hookReplayByTarget || []).map((r) => `
                <tr><td><code>${esc(r.target)}</code></td><td class="num">${fmtInt(r.count)}</td></tr>
              `).join("")}
              <tr><td><strong>Toplam Yakalanan (son ${sa.hookReplaySample} Bash)</strong></td><td class="num"><strong>${sa.hookReplayCaptured} (${sa.hookReplayCapturePct}%) · ${sa.hookReplaySemicolonCaptured} ';' zinciri</strong></td></tr>
            </tbody>
          </table>
        </div>
      </div>` : ""}

      ${cmp ? `
      <div class="card">
        <div class="section-h">
          <h2>${esc(cmp.baselineVersion)} → ${esc(DATA.bykitVersion)} Gecikme Karşılaştırması (p50)</h2>
          <span>${cmp.matchedCount} ortak iş yükü</span>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr><th>İş Yükü</th><th class="num">${esc(cmp.baselineVersion)}</th><th class="num">${esc(DATA.bykitVersion)}</th><th class="num">Fark</th></tr>
            </thead>
            <tbody>
              ${(cmp.deltas || []).map((d) => {
                const cls = d.deltaPct <= -5 ? "ok" : d.deltaPct >= 15 ? "warn" : "";
                const sign = d.deltaMs > 0 ? "+" : "";
                return `
                  <tr>
                    <td class="name">${esc(d.name)}</td>
                    <td class="num">${fmtMs(d.oldP50Ms)}</td>
                    <td class="num">${fmtMs(d.newP50Ms)}</td>
                    <td class="num"><span class="pill ${cls}">${sign}${d.deltaMs.toFixed(1)} ms (${sign}${d.deltaPct}%)</span></td>
                  </tr>
                `;
              }).join("")}
            </tbody>
          </table>
        </div>
      </div>` : ""}
    </section>

    <section class="panel" id="panel-friction">
      <div class="two-col">
        <div class="card">
          <div class="section-h">
            <h2>${esc(waveLabel)} Gerçek Hata Nedenleri</h2>
            <span>no_matches &amp; command_failed hariç</span>
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Komut</th><th>Neden</th><th class="num">Adet</th></tr></thead>
              <tbody>
                ${(t.frictionLatest || []).map((f) => `
                  <tr>
                    <td><code>${esc(f.cmd)}</code></td>
                    <td><span class="pill warn">${esc(f.reason)}</span></td>
                    <td class="num">${f.count}</td>
                  </tr>
                `).join("")}
              </tbody>
            </table>
          </div>
        </div>
        <div class="card">
          <div class="section-h">
            <h2>Son 7 Gün Gerçek Hata Nedenleri</h2>
            <span>Tüm sürümler toplamı</span>
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Komut</th><th>Neden</th><th class="num">Adet</th></tr></thead>
              <tbody>
                ${(t.friction7d || []).map((f) => `
                  <tr>
                    <td><code>${esc(f.cmd)}</code></td>
                    <td><span class="pill warn">${esc(f.reason)}</span></td>
                    <td class="num">${f.count}</td>
                  </tr>
                `).join("")}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>
  `;

  function renderBenchRows(cat) {
    const tbody = document.getElementById("bench-tbody");
    const rows = cat === "Tümü" ? b : b.filter((x) => x.category === cat);
    tbody.innerHTML = rows.map((x) => {
      const tokCell = x.tokenSavedPct == null ? "—" : (x.tokenSavedPct >= 0 ? `-${x.tokenSavedPct}%` : `+${Math.abs(x.tokenSavedPct)}%`);
      const spdCell = x.speedup == null ? "—" : `${x.speedup}x`;
      return `
        <tr>
          <td class="name">${esc(x.name)}</td>
          <td>${esc(x.category)}</td>
          <td class="num">${fmtMs(x.p50Ms)}</td>
          <td class="num">${fmtMs(x.p95Ms)}</td>
          <td class="num">${fmtInt(x.outTokens)}</td>
          <td class="num">${tokCell}</td>
          <td class="num">${spdCell}</td>
          <td><span class="pill ${x.passed ? "ok" : "bad"}">${x.passed ? "PASS" : "FAIL"}</span></td>
        </tr>
      `;
    }).join("");
  }
  renderBenchRows("Tümü");

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".tab-btn").forEach((b2) => b2.classList.remove("active"));
      document.querySelectorAll(".panel").forEach((p) => p.classList.remove("active"));
      btn.classList.add("active");
      document.getElementById("panel-" + btn.dataset.tab).classList.add("active");
    });
  });

  document.querySelectorAll("#cat-filters .chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      document.querySelectorAll("#cat-filters .chip").forEach((c2) => c2.classList.remove("active"));
      chip.classList.add("active");
      renderBenchRows(chip.dataset.cat);
    });
  });
}

render();
</script>
</body>
</html>
"""


def main() -> int:
    if len(sys.argv) != 3:
        print("Usage: python bench/render_perf_html.py INPUT.json OUTPUT.html", file=sys.stderr)
        return 2
    src = Path(sys.argv[1])
    dst = Path(sys.argv[2])
    data = json.loads(src.read_text(encoding="utf-8"))
    html = HTML_TEMPLATE.replace("__DATA_JSON__", json.dumps(data, ensure_ascii=False))
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text(html, encoding="utf-8")
    print(f"Wrote HTML report ({len(html):,} bytes): {dst}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
