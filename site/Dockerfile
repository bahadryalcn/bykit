FROM nginxinc/nginx-unprivileged:stable-alpine@sha256:f5116ed4606f3eb015dd4a8e28cb9b351476dc0ad4bc6e9f93b19cec130cdf03

COPY site/nginx.conf /etc/nginx/conf.d/default.conf
COPY site/index.html site/styles.css site/site.js /srv/bykit/
COPY site/benchmarks.html site/benchmarks.css site/benchmarks.js site/bench-charts.js /srv/bykit/
COPY site/robots.txt site/sitemap.xml site/llms.txt /srv/bykit/
COPY site/install.sh site/install.ps1 /srv/bykit/
COPY site/assets/ /srv/bykit/assets/

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD wget -q --spider http://127.0.0.1:8080/healthz || exit 1
