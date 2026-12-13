FROM node:24.22.1-bookworm-slim AS build
WORKDIR /app/site/ui
COPY site/ui/package*.json ./
RUN npm ci --no-audit --no-fund
# Public IndexNow ownership file. Keep the same key across content-only rebuilds.
RUN node -e "const key = require('node:crypto').randomBytes(16).toString('hex'); require('node:fs').mkdirSync('/indexnow'); require('node:fs').writeFileSync('/indexnow/' + key + '.txt', key)"
COPY site/ /app/site/
COPY SPEC.md /app/
COPY skills/bykit/SKILL.md /app/skills/bykit/
ENV ASTRO_TELEMETRY_DISABLED=1
RUN npm run build && npm test

FROM nginxinc/nginx-unprivileged:stable-alpine@sha256:f5116ed4606f3eb015dd4a8e28cb9b351476dc0ad4bc6e9f93b19cec130cdf03

COPY site/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/site/ui/dist/ /srv/bykit/
COPY --from=build /indexnow/ /srv/bykit/

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD wget -q --spider http://127.0.0.1:8080/healthz || exit 1
