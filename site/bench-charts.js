// Concentric rings for the benchmark overview, drawn in SVG with no dependencies.
// Each ring is the share of tasks where Bykit used less; benchmarks.js supplies the data.
const BenchCharts = (() => {
  const SVG = "http://www.w3.org/2000/svg";
  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  function svg(tag, attrs, parent) {
    const node = document.createElementNS(SVG, tag);
    for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
    if (parent) parent.append(node);
    return node;
  }

  function html(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  const percent = (share) => (share === null || share === undefined ? "No data" : `${Math.round(share * 100)}%`);

  function rings(host, legend, items, center) {
    const size = 220;
    const stroke = 13;
    const gap = 6;
    const mid = size / 2;
    const plot = svg("svg", {
      viewBox: `0 0 ${size} ${size}`,
      class: "ring-svg",
      role: "img",
      "aria-label": items.map((item) => `${item.label}: ${percent(item.share)}`).join(". "),
    });
    const groups = items.map((item, index) => {
      const radius = mid - stroke / 2 - 2 - index * (stroke + gap);
      const length = 2 * Math.PI * radius;
      const group = svg("g", { class: "ring" }, plot);
      svg("circle", { cx: mid, cy: mid, r: radius, class: "ring-track", "stroke-width": stroke }, group);
      const arc = svg("circle", {
        cx: mid, cy: mid, r: radius, class: "ring-arc", "stroke-width": stroke,
        transform: `rotate(-90 ${mid} ${mid})`,
      }, group);
      const filled = item.share === null ? 0 : Math.max(0.001, item.share) * length;
      const final = `${filled} ${length}`;
      arc.style.transitionDelay = `${index * 90}ms`;
      if (reduceMotion.matches) {
        arc.style.strokeDasharray = final;
      } else {
        arc.style.strokeDasharray = `0 ${length}`;
        requestAnimationFrame(() => requestAnimationFrame(() => { arc.style.strokeDasharray = final; }));
      }
      const label = svg("text", {
        x: mid - 7, y: mid - radius + 3.5, "text-anchor": "end",
        class: item.share !== null && item.share > 0.93 ? "ring-label is-on-arc" : "ring-label",
      }, group);
      label.textContent = item.short;
      return group;
    });
    const centerValue = svg("text", { x: mid, y: mid + 3, "text-anchor": "middle", class: "ring-center-value" }, plot);
    const centerCaption = svg("text", { x: mid, y: mid + 19, "text-anchor": "middle", class: "ring-center-caption" }, plot);

    const rows = items.map((item, index) => {
      const row = html("li", null, "ring-legend-item");
      row.tabIndex = 0;
      row.append(html("span", item.label, "ring-legend-name"), html("strong", percent(item.share)), html("small", item.detail));
      row.addEventListener("pointerenter", () => highlight(index));
      row.addEventListener("pointerleave", () => highlight(-1));
      row.addEventListener("focus", () => highlight(index));
      row.addEventListener("blur", () => highlight(-1));
      return row;
    });

    function highlight(active) {
      groups.forEach((group, index) => group.classList.toggle("is-dim", active >= 0 && index !== active));
      rows.forEach((row, index) => row.classList.toggle("is-dim", active >= 0 && index !== active));
      const item = items[active];
      centerValue.textContent = item ? percent(item.share) : center.value;
      centerCaption.textContent = item ? item.short.toLowerCase() : center.caption;
    }

    highlight(-1);
    host.replaceChildren(plot);
    legend.replaceChildren(...rows);
  }

  return { rings };
})();
