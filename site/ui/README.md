The static pages load the checked-in `site/bench-charts.js`. Edit `charts.jsx`
and rebuild from this directory with `npm ci` followed by `npm run build`.
Commit the generated bundle alongside source changes. Docker serves static
files and needs no Node runtime.

PanelUI uses Preact compatibility mode. Component styles live in
`../styles.css` and `../benchmarks.css`. The home page loads the bundle
for its KPI meters. The benchmark page uses BarChart for matched tasks and
RingChart for the overview. Native meters and tables work without the bundle.
