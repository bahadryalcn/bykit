// Hand-written SVG charts for the benchmark overview: concentric rings, a radar,
// a ratio heatmap and a log-log scatter. No dependencies; benchmarks.js calls them.
const BenchCharts = (() => {
  const SVG = "http://www.w3.org/2000/svg";
  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const whole = new Intl.NumberFormat("en");
  const two = new Intl.NumberFormat("en", { maximumFractionDigits: 2 });

  function svg(tag, attrs = {}, parent) {
    const node = document.createElementNS(SVG, tag);
    for (const [name, value] of Object.entries(attrs)) {
      if (value !== null && value !== undefined) node.setAttribute(name, value);
    }
    if (parent) parent.append(node);
    return node;
  }

  function html(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  const percent = (share) => (share === null || share === undefined ? "—" : `${Math.round(share * 100)}%`);

  // One tooltip for every chart; positioned next to the pointer and kept inside the viewport.
  const tip = html("div", null, "viz-tooltip");
  tip.hidden = true;
  tip.setAttribute("aria-hidden", "true");
  document.body.append(tip);

  function showTip(event, title, lines) {
    tip.replaceChildren(html("strong", title));
    for (const [label, value] of lines) {
      const row = html("span");
      row.append(html("em", label), html("b", value));
      tip.append(row);
    }
    tip.hidden = false;
    const box = tip.getBoundingClientRect();
    let x = event.clientX + 14;
    let y = event.clientY + 14;
    if (x + box.width > window.innerWidth - 8) x = event.clientX - box.width - 14;
    if (y + box.height > window.innerHeight - 8) y = event.clientY - box.height - 14;
    tip.style.transform = `translate(${Math.max(8, x)}px, ${Math.max(8, y)}px)`;
  }

  function hideTip() {
    tip.hidden = true;
  }

  // Rings: each ring is the share of comparisons where Bykit used less or equal, outermost first.
  function rings(host, legend, items, center) {
    const size = 220;
    const stroke = 12;
    const gap = 6;
    const mid = size / 2;
    const plot = svg("svg", {
      viewBox: `0 0 ${size} ${size}`,
      class: "ring-svg",
      role: "img",
      "aria-label": items.map((item) => `${item.label}: ${percent(item.share)}`).join(". "),
    });
    const groups = [];
    items.forEach((item, index) => {
      const radius = mid - stroke / 2 - 2 - index * (stroke + gap);
      const length = 2 * Math.PI * radius;
      const group = svg("g", { class: "ring" }, plot);
      svg("circle", { cx: mid, cy: mid, r: radius, class: "ring-track", "stroke-width": stroke }, group);
      const arc = svg("circle", {
        cx: mid, cy: mid, r: radius, class: "ring-arc", "stroke-width": stroke,
        transform: `rotate(-90 ${mid} ${mid})`,
      }, group);
      const filled = item.share === null ? 0 : Math.max(0.001, item.share) * length;
      arc.style.strokeDasharray = `0 ${length}`;
      arc.style.transitionDelay = `${index * 90}ms`;
      if (reduceMotion.matches) arc.style.strokeDasharray = `${filled} ${length}`;
      else requestAnimationFrame(() => requestAnimationFrame(() => { arc.style.strokeDasharray = `${filled} ${length}`; }));
      const label = svg("text", {
        x: mid - 6, y: mid - radius + 3.4, "text-anchor": "end",
        class: item.share !== null && item.share > 0.93 ? "ring-label is-on-arc" : "ring-label",
      }, group);
      label.textContent = item.short;
      const hit = svg("circle", {
        cx: mid, cy: mid, r: radius, class: "ring-hit", "stroke-width": stroke + gap,
      }, group);
      hit.addEventListener("pointerenter", () => focusRing(index));
      hit.addEventListener("pointerleave", () => focusRing(-1));
      groups.push(group);
    });
    const centerValue = svg("text", { x: mid, y: mid + 2, "text-anchor": "middle", class: "ring-center-value" }, plot);
    const centerCaption = svg("text", { x: mid, y: mid + 17, "text-anchor": "middle", class: "ring-center-caption" }, plot);

    const rows = items.map((item, index) => {
      const row = html("li", null, "ring-legend-item");
      row.tabIndex = 0;
      const name = html("span", item.label, "ring-legend-name");
      const value = html("strong", percent(item.share));
      const detail = html("small", item.detail);
      row.append(name, value, detail);
      row.addEventListener("pointerenter", () => focusRing(index));
      row.addEventListener("pointerleave", () => focusRing(-1));
      row.addEventListener("focus", () => focusRing(index));
      row.addEventListener("blur", () => focusRing(-1));
      return row;
    });

    function focusRing(active) {
      groups.forEach((group, index) => group.classList.toggle("is-dim", active >= 0 && index !== active));
      rows.forEach((row, index) => row.classList.toggle("is-dim", active >= 0 && index !== active));
      const item = items[active];
      centerValue.textContent = item ? percent(item.share) : center.value;
      centerCaption.textContent = item ? item.short : center.caption;
    }

    focusRing(-1);
    host.replaceChildren(plot);
    legend.replaceChildren(...rows);
  }

  // Radar: one shape per platform over the same axes, 0 to 100%.
  function radar(host, legend, axes, series) {
    const width = 320;
    const height = 280;
    const cx = width / 2;
    const cy = height / 2 + 4;
    const radius = 96;
    const angle = (index) => (-Math.PI / 2) + (index * 2 * Math.PI) / axes.length;
    const point = (index, share) => [cx + Math.cos(angle(index)) * radius * share, cy + Math.sin(angle(index)) * radius * share];
    const plot = svg("svg", {
      viewBox: `0 0 ${width} ${height}`,
      class: "radar-svg",
      role: "img",
      "aria-label": series.map((s) => `${s.label}: ${axes.map((a) => `${a.label} ${percent(s.values[a.key])}`).join(", ")}`).join(". "),
    });
    for (const level of [0.25, 0.5, 0.75, 1]) {
      svg("polygon", {
        points: axes.map((_, index) => point(index, level).join(",")).join(" "),
        class: level === 0.5 ? "radar-grid is-half" : "radar-grid",
      }, plot);
    }
    axes.forEach((axis, index) => {
      const [x, y] = point(index, 1);
      svg("line", { x1: cx, y1: cy, x2: x, y2: y, class: "radar-axis" }, plot);
      const [lx, ly] = point(index, 1.17);
      const cos = Math.cos(angle(index));
      const text = svg("text", {
        x: lx, y: ly + 4,
        "text-anchor": Math.abs(cos) < 0.2 ? "middle" : cos > 0 ? "start" : "end",
        class: "radar-label",
      }, plot);
      text.textContent = axis.label;
    });
    const [hx, hy] = point(0, 0.5);
    const [rx, ry] = point(1, 0.5);
    const halfLabel = svg("text", { x: (hx + rx) / 2 + 5, y: (hy + ry) / 2 - 4, class: "radar-scale" }, plot);
    halfLabel.textContent = "50%";

    const shapes = svg("g", { class: "radar-shapes" }, plot);
    for (const s of series) {
      const group = svg("g", { class: "radar-series", style: `--series:${s.color}` }, shapes);
      svg("polygon", {
        points: axes.map((axis, index) => point(index, s.values[axis.key] ?? 0).join(",")).join(" "),
        class: "radar-shape",
      }, group);
      axes.forEach((axis, index) => {
        const share = s.values[axis.key];
        if (share === null || share === undefined) return;
        const [x, y] = point(index, share);
        const dot = svg("circle", { cx: x, cy: y, r: 3.6, class: "radar-dot" }, group);
        const hit = svg("circle", { cx: x, cy: y, r: 11, class: "radar-hit" }, group);
        const lines = [[axis.label, percent(share)], ["Comparisons", whole.format(s.counts[axis.key] ?? 0)]];
        hit.addEventListener("pointermove", (event) => { dot.classList.add("is-active"); showTip(event, s.label, lines); });
        hit.addEventListener("pointerleave", () => { dot.classList.remove("is-active"); hideTip(); });
      });
    }
    if (!reduceMotion.matches) {
      shapes.classList.add("is-hidden");
      requestAnimationFrame(() => requestAnimationFrame(() => shapes.classList.remove("is-hidden")));
    }
    host.replaceChildren(plot);
    legend.replaceChildren(...series.map((s) => {
      const item = html("li", null, "viz-legend-item");
      const swatch = html("span", null, "viz-swatch");
      swatch.style.background = s.color;
      item.append(swatch, html("span", s.label), html("small", `${whole.format(s.total)} comparisons`));
      return item;
    }));
  }

  // Heatmap: rival tools down, metrics across; cell tint shows how far the median ratio is from 1×.
  function level(ratio) {
    const distance = Math.abs(Math.log2(ratio));
    if (distance < Math.log2(1.04)) return 0;
    if (distance < Math.log2(1.4)) return 1;
    if (distance < 1) return 2;
    if (distance < 2) return 3;
    return 4;
  }

  function heatmap(host, columns, rows, selected, onSelect) {
    const table = html("table", null, "heat-table");
    const caption = html("caption", "Median ratio of each tool to Bykit, by metric", "sr-only");
    const head = html("thead");
    const headRow = html("tr");
    headRow.append(html("th", "Compared tool"), html("th", "Pairs"));
    for (const column of columns) headRow.append(html("th", column.label));
    for (const cell of headRow.children) cell.scope = "col";
    head.append(headRow);
    const body = html("tbody");
    for (const row of rows) {
      const line = html("tr");
      const name = html("th");
      name.scope = "row";
      const button = html("button", row.label, "heat-tool");
      button.type = "button";
      button.dataset.overviewTool = row.toolId;
      button.setAttribute("aria-pressed", String(selected === row.toolId));
      button.addEventListener("click", () => onSelect(row.toolId));
      name.append(button);
      line.append(name, html("td", whole.format(row.count), "heat-count"));
      for (const column of columns) {
        const ratio = row.ratios[column.key];
        const cell = html("td", null, "heat-cell");
        if (ratio === null || ratio === undefined) {
          cell.dataset.tone = "none";
          cell.append(html("span", "—"));
        } else {
          const step = level(ratio);
          cell.dataset.tone = step === 0 ? "same" : ratio > 1 ? "good" : "bad";
          cell.dataset.level = String(step);
          cell.append(html("span", column.format(ratio)));
          cell.title = `${row.label}, ${column.label.toLowerCase()}: ${column.format(ratio)}`;
        }
        line.append(cell);
      }
      body.append(line);
    }
    table.append(caption, head, body);
    host.replaceChildren(table);
  }

  // Scatter: one dot per complete comparison, log2 of each ratio, coloured by platform.
  const scatterState = new WeakMap();

  function powerLabel(power) {
    if (power === 0) return "1×";
    return power > 0 ? `${whole.format(2 ** power)}×` : `1/${whole.format(2 ** -power)}`;
  }

  function scatter(host, legend, points, series, quadrants) {
    scatterState.set(host, { points, series, quadrants });
    if (!host.dataset.observed) {
      host.dataset.observed = "true";
      let lastWidth = 0;
      new ResizeObserver(() => {
        const width = Math.round(host.clientWidth);
        if (width && width !== lastWidth) {
          lastWidth = width;
          const state = scatterState.get(host);
          if (state) drawScatter(host, state);
        }
      }).observe(host);
    }
    drawScatter(host, { points, series, quadrants });
    legend.replaceChildren(...series.map((s) => {
      const item = html("li", null, "viz-legend-item");
      const swatch = html("span", null, "viz-swatch is-dot");
      swatch.style.background = s.color;
      item.append(swatch, html("span", s.label), html("small", whole.format(points.filter((p) => p.series === s.id).length)));
      return item;
    }));
  }

  function drawScatter(host, { points, series, quadrants }) {
    const width = Math.max(280, Math.round(host.clientWidth || 640));
    const height = Math.round(Math.min(420, Math.max(280, width * 0.5)));
    const margin = { top: 14, right: 14, bottom: 40, left: 46 };
    const xs = points.map((p) => Math.log2(p.x));
    const ys = points.map((p) => Math.log2(p.y));
    const extent = (values) => {
      const low = Math.floor(Math.min(-1, ...values) - 0.15);
      const high = Math.ceil(Math.max(1, ...values) + 0.6);
      return [low, high];
    };
    const [x0, x1] = extent(xs);
    const [y0, y1] = extent(ys);
    const sx = (v) => margin.left + ((v - x0) / (x1 - x0)) * (width - margin.left - margin.right);
    const sy = (v) => height - margin.bottom - ((v - y0) / (y1 - y0)) * (height - margin.top - margin.bottom);
    const colors = new Map(series.map((s) => [s.id, s.color]));
    const plot = svg("svg", {
      viewBox: `0 0 ${width} ${height}`, width, height, class: "scatter-svg", role: "img",
      "aria-label": `${points.length} comparisons. ${quadrants.map((q) => `${q.label}: ${q.count}`).join(". ")}.`,
    });
    const stepX = x1 - x0 > 10 ? 2 : 1;
    const stepY = y1 - y0 > 10 ? 2 : 1;
    for (let power = x0; power <= x1; power += 1) {
      if (power % stepX !== 0) continue;
      svg("line", { x1: sx(power), x2: sx(power), y1: margin.top, y2: height - margin.bottom, class: power === 0 ? "scatter-base" : "scatter-grid" }, plot);
      const tick = svg("text", { x: sx(power), y: height - margin.bottom + 16, "text-anchor": "middle", class: "scatter-tick" }, plot);
      tick.textContent = powerLabel(power);
    }
    for (let power = y0; power <= y1; power += 1) {
      if (power % stepY !== 0) continue;
      svg("line", { x1: margin.left, x2: width - margin.right, y1: sy(power), y2: sy(power), class: power === 0 ? "scatter-base" : "scatter-grid" }, plot);
      const tick = svg("text", { x: margin.left - 8, y: sy(power) + 4, "text-anchor": "end", class: "scatter-tick" }, plot);
      tick.textContent = powerLabel(power);
    }
    const xTitle = svg("text", { x: width - margin.right, y: height - 6, "text-anchor": "end", class: "scatter-title" }, plot);
    xTitle.textContent = "Time ratio → Bykit faster";
    const yTitle = svg("text", { x: margin.left - 38, y: margin.top + 2, class: "scatter-title", transform: `rotate(-90 ${margin.left - 38} ${margin.top + 2})`, "text-anchor": "end" }, plot);
    yTitle.textContent = "Token ratio → Bykit fewer";

    const corners = {
      "top-right": [width - margin.right - 6, margin.top + 14, "end"],
      "top-left": [margin.left + 6, margin.top + 14, "start"],
      "bottom-right": [width - margin.right - 6, height - margin.bottom - 8, "end"],
      "bottom-left": [margin.left + 6, height - margin.bottom - 8, "start"],
    };
    for (const quadrant of width >= 560 ? quadrants : []) {
      const [x, y, anchor] = corners[quadrant.corner];
      const text = svg("text", { x, y, "text-anchor": anchor, class: "scatter-quadrant" }, plot);
      text.textContent = `${quadrant.label} · ${whole.format(quadrant.count)}`;
    }

    const dots = svg("g", { class: "scatter-dots" }, plot);
    const placed = points.map((p) => {
      const x = sx(Math.log2(p.x));
      const y = sy(Math.log2(p.y));
      svg("circle", { cx: x, cy: y, r: 4, class: "scatter-dot", fill: colors.get(p.series) }, dots);
      return { x, y, p };
    });
    const focus = svg("circle", { r: 7, class: "scatter-focus", visibility: "hidden" }, plot);
    plot.addEventListener("pointermove", (event) => {
      const box = plot.getBoundingClientRect();
      const mx = ((event.clientX - box.left) / box.width) * width;
      const my = ((event.clientY - box.top) / box.height) * height;
      let best = null;
      let bestDistance = 18 * 18;
      for (const item of placed) {
        const distance = (item.x - mx) ** 2 + (item.y - my) ** 2;
        if (distance < bestDistance) {
          best = item;
          bestDistance = distance;
        }
      }
      if (!best) {
        focus.setAttribute("visibility", "hidden");
        hideTip();
        return;
      }
      focus.setAttribute("cx", best.x);
      focus.setAttribute("cy", best.y);
      focus.setAttribute("stroke", colors.get(best.p.series));
      focus.setAttribute("visibility", "visible");
      showTip(event, best.p.title, best.p.lines);
    });
    plot.addEventListener("pointerleave", () => {
      focus.setAttribute("visibility", "hidden");
      hideTip();
    });
    const counts = html("ul", null, "scatter-quadrants");
    for (const quadrant of quadrants) {
      const item = html("li", `${quadrant.label}: `);
      item.append(html("strong", whole.format(quadrant.count)));
      counts.append(item);
    }
    host.replaceChildren(plot, ...(width >= 560 ? [] : [counts]));
  }

  return { rings, radar, heatmap, scatter, two };
})();
