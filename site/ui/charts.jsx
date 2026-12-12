import { render } from "preact";
import { useState } from "preact/hooks";
import { createPortal } from "preact/compat";
import { BarChart, Kpi, RingChart } from "panelui-web";

// Read the published values before site.js starts the count-up animation.
for (const slot of document.querySelectorAll(".kpi-strip [data-metric]")) {
  const number = slot.nextElementSibling.textContent.trim();
  render(
    <Kpi>
      <Kpi.Title>{slot.dataset.metric}</Kpi.Title>
      {number.endsWith("%") && <Kpi.Progress aria-hidden="true" value={parseFloat(number)} />}
    </Kpi>,
    slot,
  );
}

const percent = share => share == null ? "No data" : Math.round(share * 100) + "%";

function Overview({ items, legend, center }) {
  const [active, select] = useState(-1);
  const data = items.map(item => ({
    label: item.label, value: item.share ?? 0, maxValue: 1,
  }));
  const selected = items[active];
  return <>
    <RingChart data={data} strokeWidth={12} ringGap={6}
      activeIndex={active} onActiveIndexChange={select}
      label="Share of benchmark pairs where Bykit used less"
      labelForDatum={({ label }, i) => label + ": " + percent(items[i].share)}>
      {items.map((item, i) => <RingChart.Ring key={item.short} index={i} lineCap="butt" />)}
      <RingChart.Center>{() => <>
        <strong>{selected ? percent(selected.share) : center.value}</strong>
        <small>{selected ? selected.short : center.caption}</small>
      </>}</RingChart.Center>
    </RingChart>
    {createPortal(items.map((item, i) =>
      <li key={item.short} tabIndex={0}
        className={"ring-legend-item" + (active >= 0 && active !== i ? " is-dim" : "")}
        style={{ "--swatch": "var(--chart-" + (i + 1) + ")" }}
        onPointerEnter={() => select(i)} onPointerLeave={() => select(-1)}
        onFocus={() => select(i)} onBlur={() => select(-1)}>
        <span className="ring-legend-name">{item.label}</span>
        <strong>{percent(item.share)}</strong>
        <small>{item.detail}</small>
      </li>
    ), legend)}
  </>;
}

let activePlot;
let observer;
window.BenchCharts = {
  bars(host, data, maximum, unit) {
    observer?.disconnect();
    if (activePlot) render(null, activePlot);
    activePlot = host;
    observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (!width || !height) return;
      render(null, host);
      host.replaceChildren();
      render(
        <BarChart data={data} compact orientation="horizontal"
          yDomain={[0, maximum]} aspectRatio={width / height}
          barWidth={16} minBarLength={0} cornerRadius={3}
          animationDuration={0} domainDuration={0}
          label={unit} labelForDatum={row => row.name + " " + row.value + " " + unit}>
          <BarChart.Bar dataKey="value" color="chart-1" />
        </BarChart>, host);
    });
    observer.observe(host);
  },
  rings(host, legend, items, center) {
    // A platform change clears the pinned ring and the legend selection.
    render(null, host);
    render(<Overview items={items} legend={legend} center={center} />, host);
  },
};
