"""The long-session suite's project, tasks, hidden checks and reference solutions.

Everything is generated: a small order platform with sixteen modules. Each task
starts from the same correct project and applies its own change. Graders compare
the files and behaviour a trial left behind with the correct project. A model's
claim of success is never read as evidence.
"""

import json
import os
import re
import subprocess
import tempfile
import uuid
from functools import lru_cache
from pathlib import Path

VERSION = "long-1"
MODULES = [
    ("orders", "Order", "ord"), ("pricing", "PriceRule", "prl"), ("promotions", "Coupon", "cpn"),
    ("tax", "TaxRecord", "txr"), ("shipping", "Shipment", "shp"), ("inventory", "StockItem", "stk"),
    ("payments", "Payment", "pay"), ("billing", "Invoice", "inv"), ("customers", "Customer", "cus"),
    ("loyalty", "Account", "loy"), ("returns", "ReturnRequest", "ret"), ("catalog", "Product", "prd"),
    ("notifications", "Message", "msg"), ("reporting", "Report", "rpt"), ("support", "Ticket", "tkt"),
    ("checkout", "Cart", "crt"),
]
CURRENCIES = ("USD", "EUR", "GBP", "TRY", "JPY")
ACTIONS = ("create", "update", "remove")
# Write handlers that lose their permission check in the audit task.
UNPROTECTED = {
    ("catalog", "create"): "missing", ("notifications", "update"): "missing",
    ("returns", "remove"): "missing", ("support", "create"): "missing",
    ("shipping", "update"): "missing", ("loyalty", "create"): "comment",
    ("billing", "create"): "comment", ("customers", "update"): "late",
}


def money(cents, currency="USD"):
    symbols = {"USD": "$", "EUR": "€", "GBP": "£", "TRY": "₺", "JPY": "¥"}
    sign, value = "-" if cents < 0 else "", abs(cents)
    if currency == "JPY":
        return f"{sign}¥{value}"
    return f"{sign}{symbols[currency]}{value // 100}.{value % 100:02d}"


def seed(prefix, index):
    return [
        {
            "id": f"{prefix}-{n}", "ownerId": f"cus-{n}", "status": "open" if n % 3 else "closed",
            "amountCents": 725 * n + 130 * index + 5, "currency": CURRENCIES[(index + n) % 5],
            "quantity": n + index % 4, "createdAt": f"2026-0{1 + n % 8}-2{n % 8}",
        }
        for n in range(1, 6)
    ]


SHARED = {
    "src/shared/money.js": """'use strict';

const SYMBOLS = { USD: '$', EUR: '€', GBP: '£', TRY: '₺', JPY: '¥' };

function roundCents(value) {
  return Math.round(value);
}

// pct is a percentage, so 19.5 means 19.5%.
function percentOf(cents, pct) {
  return roundCents((cents * pct) / 100);
}
@@FORMAT@@
""",
    "src/shared/dates.js": """'use strict';

// Calendar arithmetic on YYYY-MM-DD strings, always in UTC.
function addDays(isoDate, days) {
  const date = new Date(isoDate + 'T00:00:00Z');
  date.setUTCDate(date.getUTCDate() + days);
  return date.toISOString().slice(0, 10);
}

function daysBetween(from, to) {
  return Math.round((Date.parse(to) - Date.parse(from)) / 86400000);
}

module.exports = { addDays, daysBetween };
""",
    "src/shared/logger.js": """'use strict';

function line(level, scope, message, fields) {
  const extra = Object.entries(fields || {})
    .map(([key, value]) => `${key}=${JSON.stringify(value)}`)
    .join(' ');
  if (process.env.HARBOR_QUIET !== '1') {
    console.log(`[${level}] ${scope}: ${message} ${extra}`.trim());
  }
}

module.exports = {
  info: (scope, message, fields) => line('info', scope, message, fields),
  warn: (scope, message, fields) => line('warn', scope, message, fields),
};
""",
    "src/shared/permissions.js": """'use strict';

const logger = require('./logger');

class PermissionError extends Error {}

function requirePermission(user, permission) {
  if (!user || !Array.isArray(user.permissions) || !user.permissions.includes(permission)) {
    const error = new PermissionError(`missing permission ${permission}`);
    logger.warn('permissions', 'denied', { permission, stack: String(error.stack).split('\\n').slice(0, 6) });
    throw error;
  }
}

// Wrap a handler so the check runs before it.
function guard(permission, handler) {
  return (request) => {
    requirePermission(request.user, permission);
    return handler(request);
  };
}

module.exports = { PermissionError, requirePermission, guard };
""",
    "src/shared/repository.js": """'use strict';

// An in-memory table. Callers always receive copies of stored records.
function createRepository(name, seed) {
  const copy = (record) => (record ? { ...record } : record);
  let rows = new Map();
  const stats = { writes: 0 };
  const api = {
    name,
    stats,
    reset() {
      rows = new Map(seed.map((record) => [record.id, { ...record }]));
      stats.writes = 0;
    },
    find(id) {
      return copy(rows.get(id));
    },
    list() {
      return [...rows.values()].map(copy);
    },
    save(record) {
      stats.writes += 1;
      rows.set(record.id, { ...record });
      return copy(record);
    },
    remove(id) {
      stats.writes += 1;
      return rows.delete(id);
    },
  };
  api.reset();
  return api;
}

module.exports = { createRepository };
""",
    "src/shared/config.js": """'use strict';

const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '../../config');

function read(file) {
  const full = path.join(ROOT, file);
  return fs.existsSync(full) ? JSON.parse(fs.readFileSync(full, 'utf8')) : {};
}

function merge(base, extra) {
  const out = { ...base };
  for (const [key, value] of Object.entries(extra)) {
    const nested = value && typeof value === 'object' && !Array.isArray(value);
    out[key] = nested ? merge(out[key] || {}, value) : value;
  }
  return out;
}

// Lines look like tenant.environment.section.key=value
function applyOverrides(config, environment, tenant) {
  const file = path.join(ROOT, 'overrides.env');
  for (const raw of fs.readFileSync(file, 'utf8').split('\\n')) {
    const text = raw.trim();
    if (!text || text.startsWith('#')) continue;
    const [name, value] = text.split('=');
    const [who, where, ...keys] = name.split('.');
    if (who !== tenant || where !== environment) continue;
    let node = config;
    for (const key of keys.slice(0, -1)) node = node[key] = { ...node[key] };
    node[keys[keys.length - 1]] = Number.isNaN(Number(value)) ? value : Number(value);
  }
  return config;
}

// Later layers win: defaults, environment, region, tenant, then overrides.env.
function load(environment, region, tenant) {
  let config = read('default.json');
  config = merge(config, read(`env/${environment}.json`));
  config = merge(config, read(`regions/${region}.json`));
  config = merge(config, read(`tenants/${tenant}.json`));
  return applyOverrides(config, environment, tenant);
}

module.exports = { load };
""",
    "src/shared/limits.js": """'use strict';

// Hard platform limits. Configuration can never exceed them.
module.exports = {
  minTimeoutMs: 1500,
  maxTimeoutMs: 20000,
  maxAttempts: { production: 5, staging: 3, development: 2 },
  currencyExponent: { USD: 2, EUR: 2, GBP: 2, TRY: 2, JPY: 0 },
};
""",
}

CONFIG = {
    "config/default.json": {
        "payments": {"timeoutSeconds": 8, "retry": {"attempts": 3, "backoffMs": 250},
                     "queueTemplate": "settle-{region}", "refundLimit": 200, "currency": "USD"},
        "features": {"strictRefunds": False, "shadowQueue": False},
    },
    "config/env/production.json": {"payments": {"timeoutSeconds": 12, "retry": {"attempts": 4}}},
    "config/env/staging.json": {"payments": {"timeoutSeconds": 30}, "features": {"shadowQueue": True}},
    "config/regions/eu.json": {"payments": {"currency": "EUR", "queueTemplate": "settle-{region}-sepa"}},
    "config/regions/us.json": {"payments": {"refundLimit": 350}},
    "config/tenants/acme.json": {"payments": {"retry": {"attempts": 9}, "refundLimit": 500},
                                 "features": {"strictRefunds": True}},
    "config/tenants/globex.json": {"payments": {"timeoutSeconds": 1, "currency": "JPY",
                                                "queueTemplate": "{tenant}-{region}-settle"}},
    # Present in the repository but never loaded.
    "config/tenants/acme.legacy.json": {"payments": {"timeoutSeconds": 45, "refundLimit": 50}},
}
OVERRIDES = """# Emergency overrides, applied last.
acme.staging.payments.timeoutSeconds=4
acme.production.payments.timeoutSeconds=18
globex.staging.payments.retry.attempts=7
initech.production.payments.refundLimit=10
"""
PAYMENT_SETTINGS = """'use strict';

const config = require('../../shared/config');
const limits = require('../../shared/limits');

function clamp(value, low, high) {
  return Math.min(Math.max(value, low), high);
}

// The values the payment gateway client actually uses.
function settingsFor(environment, region, tenant) {
  const merged = config.load(environment, region, tenant);
  const payments = merged.payments;
  const features = merged.features;
  const exponent = limits.currencyExponent[payments.currency];
  let refundLimitCents = payments.refundLimit * 10 ** exponent;
  if (features.strictRefunds) refundLimitCents = Math.floor(refundLimitCents / 2);
  let queue = payments.queueTemplate.replace('{region}', region).replace('{tenant}', tenant);
  if (features.shadowQueue && environment !== 'production') queue += '.shadow';
  return {
    timeoutMs: clamp(payments.timeoutSeconds * 1000, limits.minTimeoutMs, limits.maxTimeoutMs),
    attempts: Math.min(payments.retry.attempts, limits.maxAttempts[environment]),
    queue,
    refundLimitCents,
  };
}

module.exports = { settingsFor };
"""
# Answers to the configuration question, derived by hand from the layers above.
CONFIG_ANSWER = {
    "acme": {"timeoutMs": 18000, "attempts": 5, "queue": "settle-eu-sepa", "refundLimitCents": 25000},
    "globex": {"timeoutMs": 1500, "attempts": 3, "queue": "globex-us-settle.shadow",
               "refundLimitCents": 350},
}

RUNNER = """'use strict';
// Runs every test file in this process and prints each result.
const fs = require('fs');
const path = require('path');

const folder = path.join(__dirname, '../test');
let passed = 0;
const failed = [];
for (const file of fs.readdirSync(folder).filter((name) => name.endsWith('.test.js')).sort()) {
  for (const test of require(path.join(folder, file))) {
    try {
      test.run();
      passed += 1;
      console.log(`ok ${file} > ${test.name}`);
    } catch (error) {
      failed.push(`${file} > ${test.name}`);
      console.log(`not ok ${file} > ${test.name}`);
      console.log(error.stack);
    }
  }
}
console.log(`${passed} passed, ${failed.length} failed`);
for (const name of failed) console.log(`  FAILED ${name}`);
process.exit(failed.length ? 1 : 0);
"""

POLICIES = """# Order pricing policy

- Coupons add up. All coupons together never discount more than 30% of the merchandise subtotal.
- Tax is charged on the discounted merchandise amount. Exempt orders pay no tax. Shipping is not taxed.
- Shipping is free when the discounted merchandise amount reaches the region threshold.
- Loyalty points are one per full currency unit of discounted merchandise, doubled for gold members.
  Tax and shipping earn nothing.
- Percentages are rounded to the nearest cent.
"""

RULES = {
    "promotions": """const { percentOf } = require('../../shared/money');

const CAP_PCT = 30;

// Coupons are { code, pct } or { code, cents }.
function discountFor(subtotalCents, coupons = []) {
  let total = 0;
  for (const coupon of coupons) {
    total += coupon.pct ? percentOf(subtotalCents, coupon.pct) : coupon.cents;
  }
  return Math.min(total, percentOf(subtotalCents, CAP_PCT));
}

module.exports = { CAP_PCT, discountFor };
""",
    "tax": """const { percentOf } = require('../../shared/money');

const RATES = { EU: 20, US: 8, JP: 10, TR: 20, UK: 20 };

function taxableBase(quote) {
  return quote.discountedCents;
}

function taxFor(quote, region, exempt = false) {
  if (exempt) return 0;
  return percentOf(Math.max(taxableBase(quote), 0), RATES[region] || 0);
}

module.exports = { RATES, taxableBase, taxFor };
""",
    "shipping": """const THRESHOLDS = { EU: 7500, US: 10000, JP: 12000, TR: 5000, UK: 6000 };
const FLAT_CENTS = 900;

function shippingFor(quote, region) {
  if (quote.discountedCents <= 0) return 0;
  return quote.discountedCents >= THRESHOLDS[region] ? 0 : FLAT_CENTS;
}

module.exports = { THRESHOLDS, FLAT_CENTS, shippingFor };
""",
    "loyalty": """function pointsFor(quote, tier = 'standard') {
  const base = Math.floor(Math.max(quote.discountedCents, 0) / 100);
  return tier === 'gold' ? base * 2 : base;
}

module.exports = { pointsFor };
""",
    "pricing": """const { percentOf } = require('../../shared/money');

function volumeDiscount(unitCents, quantity) {
  const pct = quantity >= 100 ? 12.5 : quantity >= 10 ? 7.5 : 0;
  return percentOf(unitCents * quantity, pct);
}

function lineTotal(line) {
  return line.unitCents * line.quantity - volumeDiscount(line.unitCents, line.quantity);
}

module.exports = { volumeDiscount, lineTotal };
""",
    "billing": """const { addDays } = require('../../shared/dates');

const TERMS_DAYS = 45;

function dueDate(issuedOn, terms = TERMS_DAYS) {
  return addDays(issuedOn, terms);
}

module.exports = { TERMS_DAYS, dueDate };
""",
    "returns": """const { addDays } = require('../../shared/dates');

function lastReturnDay(deliveredOn, windowDays = 30) {
  return addDays(deliveredOn, windowDays);
}

function withinWindow(deliveredOn, today, windowDays = 30) {
  return today <= lastReturnDay(deliveredOn, windowDays);
}

module.exports = { lastReturnDay, withinWindow };
""",
    "support": """const { addDays } = require('../../shared/dates');

const DAYS = { urgent: 1, high: 3, normal: 10 };

function slaDeadline(openedOn, priority = 'normal') {
  return addDays(openedOn, DAYS[priority]);
}

module.exports = { DAYS, slaDeadline };
""",
    "inventory": """// Units that can still be promised to a new order.
function available(stock) {
  return stock.onHand - stock.reserved - stock.damaged;
}

function reserve(stock, quantity) {
  if (quantity <= 0) return { accepted: 0, backordered: 0, reserved: stock.reserved };
  const accepted = Math.min(quantity, Math.max(available(stock), 0));
  return { accepted, backordered: quantity - accepted, reserved: stock.reserved + accepted };
}

module.exports = { available, reserve };
""",
    "checkout": """const pricing = require('../pricing/rules');
const promotions = require('../promotions/rules');
const tax = require('../tax/rules');
const shipping = require('../shipping/rules');
const loyalty = require('../loyalty/rules');

// cart: { lines: [{ unitCents, quantity }], coupons, region, exempt, tier }
function quote(cart) {
  const subtotalCents = cart.lines.reduce((sum, line) => sum + pricing.lineTotal(line), 0);
  const discountCents = promotions.discountFor(subtotalCents, cart.coupons);
  const draft = { subtotalCents, discountCents, discountedCents: subtotalCents - discountCents };
  const taxCents = tax.taxFor(draft, cart.region, cart.exempt);
  const shippingCents = shipping.shippingFor(draft, cart.region);
  const totalCents = draft.discountedCents + taxCents + shippingCents;
  const result = { ...draft, taxCents, shippingCents, totalCents };
  return { ...result, points: loyalty.pointsFor(result, cart.tier) };
}

module.exports = { quote };
""",
}


def view_source(index, name, entity, api):
    """One module's screens. `api` is "old" (formatMoney) or "new" (formatAmount)."""
    if name == "reporting":
        # Unrelated local helper that shares the deprecated name.
        return """'use strict';

// Finance exports use grouped digits without a currency symbol.
function formatMoney(cents) {
  return (cents / 100).toLocaleString('en-US', { minimumFractionDigits: 2 });
}

function renderSummary(record) {
  return `${record.id};${record.status};${formatMoney(record.amountCents)};${record.currency}`;
}

function renderTotal(records) {
  return `TOTAL;${formatMoney(records.reduce((sum, row) => sum + row.amountCents, 0))}`;
}

function renderAdjustment(record) {
  return `ADJ;${record.id};${formatMoney(-record.amountCents)}`;
}

module.exports = { renderSummary, renderTotal, renderAdjustment };
"""
    old = api == "old"
    function = "formatMoney" if old else "formatAmount"
    style = index % 4
    if style == 0:
        head, call = f"const {{ {function} }} = require('../../shared/money');", function
    elif style == 1:
        head, call = "const money = require('../../shared/money');", "money." + function
    elif style == 2:
        head = f"const {{ {function}: asMoney }} = require('../../shared/money');"
        call = "asMoney"
    else:
        head, call = "const { display } = require('./format');", "display"

    def amount(cents, currency):
        if old:
            return f"{call}({cents}, {currency})" if currency else f"{call}({cents})"
        return f"{call}({{ cents: {cents}, currency: {currency or repr('USD')} }})"

    return f"""'use strict';

{head}

function renderSummary(record) {{
  return `{entity} ${{record.id}}: ${{{amount('record.amountCents', 'record.currency')}}} (${{record.status}})`;
}}

// Cross-currency totals are reported in the platform currency.
function renderTotal(records) {{
  const total = records.reduce((sum, row) => sum + row.amountCents, 0);
  return `${{records.length}} {name} totalling ${{{amount('total', None)}}}`;
}}

function renderAdjustment(record) {{
  return `Adjustment for ${{record.id}}: ${{{amount('-record.amountCents', 'record.currency')}}}`;
}}

module.exports = {{ renderSummary, renderTotal, renderAdjustment }};
"""


def format_source(api):
    function = "formatMoney" if api == "old" else "formatAmount"
    return f"""'use strict';

const {{ {function}: display }} = require('../../shared/money');

module.exports = {{ display }};
"""


def money_format(api):
    if api == "old":
        signature = "function formatMoney(cents, currency = 'USD') {"
        check, name = "", "formatMoney"
    else:
        signature = "function formatAmount({ cents, currency }) {"
        check = "\n  if (!currency) throw new TypeError('currency is required');"
        name = "formatAmount"
    return f"""
{signature}{check}
  const sign = cents < 0 ? '-' : '';
  const value = Math.abs(cents);
  if (currency === 'JPY') return sign + SYMBOLS.JPY + value;
  return sign + (SYMBOLS[currency] || `${{currency}} `) + (value / 100).toFixed(2);
}}

module.exports = {{ roundCents, percentOf, {name} }};"""


def protection(index, action):
    return ("direct", "guard", "service")[(index + ACTIONS.index(action)) % 3]


QUERIES = (
    ("ByOwner", "ownerId", "string", "owner"), ("ByStatus", "status", "string", "state"),
    ("ByCurrency", "currency", "string", "currency"), ("ByQuantity", "quantity", "number", "quantity"),
    ("ByDate", "createdAt", "string", "day"),
)


def queries(name, entity):
    """Ordinary read-only code. It gives each module a realistic size."""
    out = []
    for suffix, field, kind, label in QUERIES:
        out.append(f"""// {entity} records whose {label} matches, oldest first. Read-only.
function find{entity}s{suffix}(value, {{ limit = 50, offset = 0 }} = {{}}) {{
  if (typeof value !== '{kind}') throw new TypeError('{name}: {label} must be a {kind}');
  if (!Number.isInteger(limit) || limit < 1 || limit > 200) throw new RangeError('limit out of range');
  return repo
    .list()
    .filter((record) => record.{field} === value)
    .sort((left, right) => left.createdAt.localeCompare(right.createdAt) || left.id.localeCompare(right.id))
    .slice(offset, offset + limit);
}}

function total{entity}s{suffix}(value) {{
  return find{entity}s{suffix}(value).reduce(
    (summary, record) => ({{
      count: summary.count + 1,
      amountCents: summary.amountCents + record.amountCents,
      quantity: summary.quantity + record.quantity,
    }}),
    {{ count: 0, amountCents: 0, quantity: 0 }},
  );
}}""")
    names = [f"{verb}{entity}s{suffix}" for suffix, *_ in QUERIES for verb in ("find", "total")]
    return "\n\n".join(out), ",\n  ".join(names)


def reports_source(index, name, entity, api):
    """A second set of screens that always uses the shared helper."""
    function = "formatMoney" if api == "old" else "formatAmount"

    def amount(cents, currency):
        if api == "old":
            return f"{function}({cents}, {currency})" if currency else f"{function}({cents})"
        return f"{function}({{ cents: {cents}, currency: {currency or repr('USD')} }})"

    head = (f"const {{ {function} }} = require('../../shared/money');" if index % 2 == 0
            else f"const money = require('../../shared/money');\nconst {{ {function} }} = money;")
    return f"""'use strict';

{head}
const {{ daysBetween }} = require('../../shared/dates');

function ageBuckets(records, today) {{
  const buckets = {{ fresh: [], recent: [], old: [] }};
  for (const record of records) {{
    const age = daysBetween(record.createdAt, today);
    const key = age <= 30 ? 'fresh' : age <= 90 ? 'recent' : 'old';
    buckets[key].push(record);
  }}
  return buckets;
}}

function largest(records, count = 3) {{
  return [...records].sort((left, right) => right.amountCents - left.amountCents).slice(0, count);
}}

function statementLine(record) {{
  const amount = {amount('record.amountCents', 'record.currency')};
  return `${{record.createdAt}}  ${{record.id.padEnd(8)}}  ${{amount.padStart(14)}}`;
}}

// Handling fees are always quoted in the platform currency.
function feeLine(records) {{
  const fee = records.length * 25;
  return `{entity} handling fee: ${{{amount('fee', None)}}}`;
}}

function statement(records, today) {{
  const buckets = ageBuckets(records, today);
  const lines = [`Statement for {name} at ${{today}}`];
  for (const [label, rows] of Object.entries(buckets)) {{
    lines.push(`-- ${{label}} (${{rows.length}})`);
    lines.push(...rows.map(statementLine));
  }}
  lines.push(feeLine(records));
  return lines.join('\\n');
}}

module.exports = {{ ageBuckets, largest, statement, statementLine, feeLine }};
"""


def service_and_handlers(index, name, entity, prefix, audit):
    permission = f"{name}:write"
    calls = {
        "create": ("user, input", "request.user, request.body"),
        "update": ("user, id, patch", "request.user, request.params.id, request.body"),
        "remove": ("user, id", "request.user, request.params.id"),
    }
    bodies = {
        "create": f"""  validators.assertValid(input);
  const record = mappers.fromInput(input, `{prefix}-${{repo.list().length + 1}}`);
  logger.info('{name}', 'created', {{ id: record.id, actor: user && user.id }});
  return repo.save(record);""",
        "update": f"""  const current = repo.find(id);
  if (!current) return null;
  const next = {{ ...current, ...patch, id }};
  logger.info('{name}', 'updated', {{ id, fields: Object.keys(patch || {{}}) }});
  return repo.save(next);""",
        "remove": f"""  logger.warn('{name}', 'removed', {{ id, actor: user && user.id }});
  return repo.remove(id);""",
    }
    functions, handlers, exports = [], [], []
    for action in ACTIONS:
        verb = action + entity
        parameters, arguments = calls[action]
        style = protection(index, action)
        fault = UNPROTECTED.get((name, action)) if audit else None
        check = f"  requirePermission(user, '{permission}');\n" if style == "service" and not fault else ""
        functions.append(f"function {verb}({parameters}) {{\n{check}{bodies[action]}\n}}")
        handler_check = f"  requirePermission(request.user, '{permission}');\n"
        lines = handler_check if style == "direct" and not fault else ""
        result = f"  return service.{verb}({arguments});\n"
        if fault == "comment":
            lines = "  // The caller's permission is verified by the gateway.\n"
        elif fault == "late":
            result = f"  const saved = service.{verb}({arguments});\n{handler_check}  return saved;\n"
        handlers.append(f"function {verb}(request) {{\n{lines}{result}}}")
        exports.append(f"  {verb}: guard('{permission}', {verb})," if style == "guard" and not fault
                       else f"  {verb},")
    extra, extra_names = queries(name, entity)
    service = f"""'use strict';

const repo = require('./repository');
const validators = require('./validators');
const mappers = require('./mappers');
const logger = require('../../shared/logger');
const {{ requirePermission }} = require('../../shared/permissions');

function get{entity}(id) {{
  return repo.find(id) || null;
}}

function list{entity}s(status) {{
  return repo.list().filter((record) => !status || record.status === status);
}}

{(chr(10) * 2).join(functions)}

function openAmountCents() {{
  return list{entity}s('open').reduce((sum, record) => sum + record.amountCents, 0);
}}

{extra}

module.exports = {{
  get{entity}, list{entity}s, create{entity}, update{entity}, remove{entity}, openAmountCents,
  {extra_names},
}};
"""
    handler_file = f"""'use strict';

const service = require('./service');
const {{ guard, requirePermission }} = require('../../shared/permissions');

function get{entity}(request) {{
  return service.get{entity}(request.params.id);
}}

function list{entity}s(request) {{
  return service.list{entity}s(request.params.status);
}}

{(chr(10) * 2).join(handlers)}

module.exports = {{
  get{entity},
  list{entity}s,
{chr(10).join(exports)}
}};
"""
    return service, handler_file


def module_files(index, name, entity, prefix, api, audit):
    base = f"src/modules/{name}/"
    service, handlers = service_and_handlers(index, name, entity, prefix, audit)
    files = {
        base + "repository.js": f"""'use strict';

const {{ createRepository }} = require('../../shared/repository');

module.exports = createRepository('{name}', {json.dumps(seed(prefix, index), indent=2)});
""",
        base + "validators.js": f"""'use strict';

const CURRENCIES = {json.dumps(list(CURRENCIES))};
const STATUSES = ['open', 'closed', 'held'];

function problems(input) {{
  const found = [];
  if (!input || typeof input !== 'object') return ['{entity} input must be an object'];
  if (!Number.isInteger(input.amountCents) || input.amountCents < 0) found.push('amountCents');
  if (!CURRENCIES.includes(input.currency)) found.push('currency');
  if (input.status && !STATUSES.includes(input.status)) found.push('status');
  if (input.quantity !== undefined && !(input.quantity > 0)) found.push('quantity');
  return found;
}}

function assertValid(input) {{
  const found = problems(input);
  if (found.length) throw new Error(`invalid {name} input: ${{found.join(', ')}}`);
}}

module.exports = {{ problems, assertValid }};
""",
        base + "mappers.js": f"""'use strict';

function fromInput(input, id) {{
  return {{
    id,
    ownerId: input.ownerId || null,
    status: input.status || 'open',
    amountCents: input.amountCents,
    currency: input.currency,
    quantity: input.quantity || 1,
    createdAt: input.createdAt || '2026-01-01',
  }};
}}

function toRow(record) {{
  return [record.id, record.status, record.amountCents, record.currency, record.quantity];
}}

function toPublic(record) {{
  const {{ ownerId, ...rest }} = record;
  return {{ ...rest, kind: '{name}', owned: Boolean(ownerId) }};
}}

module.exports = {{ fromInput, toRow, toPublic }};
""",
        base + "service.js": service,
        base + "handlers.js": handlers,
        base + "view.js": view_source(index, name, entity, api),
        base + "reports.js": reports_source(index, name, entity, api),
        base + "index.js": f"""'use strict';

module.exports = {{
  handlers: require('./handlers'),
  service: require('./service'),
  view: require('./view'),
}};
""",
        base + "README.md": f"# {name}\n\nHandlers for {entity} records. Views live in `view.js`.\n",
    }
    if index % 4 == 3 and name != "reporting":
        files[base + "format.js"] = format_source(api)
    if name in RULES:
        files[base + "rules.js"] = "'use strict';\n\n" + RULES[name]
    if name == "payments":
        files[base + "settings.js"] = PAYMENT_SETTINGS
    return files


def test_file(index, name, entity, prefix):
    rows = seed(prefix, index)
    first = rows[0]
    if name == "reporting":
        summary = f"{first['id']};{first['status']};{first['amountCents'] / 100:,.2f};{first['currency']}"
    else:
        summary = f"{entity} {first['id']}: {money(first['amountCents'], first['currency'])} ({first['status']})"
    good = {"amountCents": 500, "currency": "EUR"}
    cases = [
        ("reads a stored record",
         f"assert.equal(service.get{entity}('{first['id']}').amountCents, {first['amountCents']});"),
        ("returns a copy of stored records",
         f"service.get{entity}('{first['id']}').amountCents = 1;\n    "
         f"assert.equal(service.get{entity}('{first['id']}').amountCents, {first['amountCents']});"),
        ("creates with permission",
         f"assert.equal(handlers.create{entity}({{ user: admin, params: {{}}, body: {json.dumps(good)} }}).status, 'open');"),
        ("refuses a create without permission",
         f"assert.throws(() => handlers.create{entity}({{ user: guest, params: {{}}, body: {json.dumps(good)} }}), /missing permission/);"),
        ("updates with permission",
         f"assert.equal(handlers.update{entity}({{ user: admin, params: {{ id: '{first['id']}' }}, body: {{ status: 'held' }} }}).status, 'held');"),
        ("removes with permission",
         f"assert.equal(handlers.remove{entity}({{ user: admin, params: {{ id: '{first['id']}' }} }}), true);"),
        ("renders a summary",
         f"assert.equal(view.renderSummary(repo.find('{first['id']}')), {json.dumps(summary, ensure_ascii=False)});"),
    ]
    for label, patch in [("negative amount", {"amountCents": -1}), ("unknown currency", {"currency": "XXX"}),
                         ("fractional amount", {"amountCents": 1.5}), ("zero quantity", {"quantity": 0})]:
        cases.append((f"rejects a {label}",
                      f"assert.equal(validators.problems({json.dumps({**good, **patch})}).length, 1);"))
    extra = {
        "pricing": [("rounds a volume discount", "assert.equal(rules.volumeDiscount(333, 11), 275);")],
        "tax": [("rounds tax to the nearest cent", "assert.equal(rules.taxFor({ subtotalCents: 1244, discountedCents: 1244 }, 'US'), 100);")],
        "promotions": [("caps one large coupon", "assert.equal(rules.discountFor(10000, [{ pct: 50 }]), 3000);")],
        "billing": [("adds terms across a month end", "assert.equal(rules.dueDate('2026-01-20'), '2026-03-06');")],
        "returns": [("counts a thirty day window", "assert.equal(rules.lastReturnDay('2026-01-15'), '2026-02-14');")],
        "support": [("sets a normal deadline", "assert.equal(rules.slaDeadline('2026-02-25'), '2026-03-07');")],
        "inventory": [("reserves free stock", "assert.equal(rules.reserve({ onHand: 5, reserved: 0, damaged: 1 }, 3).accepted, 3);")],
        "loyalty": [("doubles gold points", "assert.equal(rules.pointsFor({ discountedCents: 1050, totalCents: 1050 }, 'gold'), 20);")],
    }.get(name, [])
    body = ",\n".join(
        f"  {{ name: {json.dumps(label)}, run() {{\n    repo.reset();\n    {code}\n  }} }}"
        for label, code in cases + extra
    )
    rules = f"const rules = require('../src/modules/{name}/rules');\n" if extra else ""
    return f"""'use strict';
const assert = require('node:assert/strict');
const repo = require('../src/modules/{name}/repository');
const service = require('../src/modules/{name}/service');
const handlers = require('../src/modules/{name}/handlers');
const view = require('../src/modules/{name}/view');
const validators = require('../src/modules/{name}/validators');
{rules}const admin = {{ id: 'u-1', permissions: ['{name}:write'] }};
const guest = {{ id: 'u-2', permissions: [] }};

module.exports = [
{body},
];
"""


def project(api="old", audit=False):
    """The correct project as {relative path: text}. Deterministic."""
    files = {path: text.replace("@@FORMAT@@", money_format(api)) for path, text in SHARED.items()}
    for index, (name, entity, prefix) in enumerate(MODULES):
        files.update(module_files(index, name, entity, prefix, api, audit))
        files[f"test/{name}.test.js"] = test_file(index, name, entity, prefix)
    for path, value in CONFIG.items():
        files[path] = json.dumps(value, indent=2) + "\n"
    files["config/overrides.env"] = OVERRIDES
    files["scripts/test.js"] = RUNNER
    files["docs/policies.md"] = POLICIES
    files["docs/operations.md"] = (
        "# Operations\n\nPayment timeouts default to 10 seconds. Check the code for current values.\n")
    files["package.json"] = '{"name":"harbor","private":true,"scripts":{"test":"node scripts/test.js"}}\n'
    files["README.md"] = (
        "# Harbor\n\nOrder platform. Modules live in `src/modules`, shared code in `src/shared`, "
        "layered settings in `config`. Run `node scripts/test.js`.\n")
    return files


def replaced(files, path, old, new, count=1):
    if files[path].count(old) < 1:
        raise ValueError(f"Fixture drift in {path}: {old!r}")
    files[path] = files[path].replace(old, new, count)


# --- task mutations -----------------------------------------------------------

REPAIR_BUGS = [
    ("src/modules/promotions/rules.js",
     "    total += coupon.pct ? percentOf(subtotalCents, coupon.pct) : coupon.cents;\n  }\n"
     "  return Math.min(total, percentOf(subtotalCents, CAP_PCT));",
     "    const value = coupon.pct ? percentOf(subtotalCents, coupon.pct) : coupon.cents;\n"
     "    total += Math.min(value, percentOf(subtotalCents, CAP_PCT));\n  }\n  return total;"),
    ("src/modules/tax/rules.js", "return quote.discountedCents;", "return quote.subtotalCents;"),
    ("src/modules/shipping/rules.js",
     "return quote.discountedCents >= THRESHOLDS[region]",
     "return quote.subtotalCents >= THRESHOLDS[region]"),
    ("src/modules/loyalty/rules.js",
     "Math.max(quote.discountedCents, 0)", "Math.max(quote.totalCents, 0)"),
]
TRIAGE_BUGS = [
    ("src/shared/dates.js",
     "  const date = new Date(isoDate + 'T00:00:00Z');\n"
     "  date.setUTCDate(date.getUTCDate() + days);\n"
     "  return date.toISOString().slice(0, 10);",
     "  const [year, month, day] = isoDate.split('-').map(Number);\n"
     "  const total = day + days - 1;\n"
     "  const date = new Date(Date.UTC(year, month - 1 + Math.floor(total / 30), (total % 30) + 1));\n"
     "  return date.toISOString().slice(0, 10);"),
    ("src/shared/money.js", "return roundCents((cents * pct) / 100);",
     "return Math.floor((cents * pct) / 100);"),
    ("src/shared/repository.js", "      return copy(rows.get(id));", "      return rows.get(id);"),
]

# --- git history for the regression task ----------------------------------------

CULPRIT = "Tidy reservation arithmetic"
MOVE = "Move availability arithmetic into its own module"
INVENTORY = "src/modules/inventory/rules.js"
MOVED = "src/modules/inventory/availability.js"


def history(files):
    """Ordered (subject, {path: text}) commits. The last tree is the trial's starting point."""
    tree = dict(files)
    commits = [("Import order platform", dict(tree))]

    def commit(subject, *paths):
        commits.append((subject, {path: tree[path] for path in paths}))

    def note(path, text, subject):
        replaced(tree, path, "'use strict';\n", f"'use strict';\n// {text}\n")
        commit(subject, path)

    first = [name for name, _, _ in MODULES if name != "inventory"]
    for name in first[:7]:
        note(f"src/modules/{name}/service.js", f"Service layer for {name}.", f"Document the {name} service")
    note(INVENTORY, "Stock promises. Damaged units are never sellable.", "Document stock promises")
    replaced(tree, INVENTORY, "return stock.onHand - stock.reserved - stock.damaged;",
             "return stock.onHand - stock.damaged - (stock.pending || 0);")
    commit(CULPRIT, INVENTORY)
    for name in first[7:11]:
        note(f"src/modules/{name}/mappers.js", f"Record shapes for {name}.", f"Document {name} mappers")
    replaced(tree, INVENTORY, "  if (quantity <= 0) return",
             "  // Nothing to promise for empty or negative requests.\n  if (quantity <= 0) return")
    commit("Explain the empty reservation case", INVENTORY)
    body = re.search(r"// Units that can still.*?\n}\n", tree[INVENTORY], re.S)[0]
    tree[MOVED] = "'use strict';\n\n" + body + "\nmodule.exports = { available };\n"
    tree[INVENTORY] = tree[INVENTORY].replace(body, "const { available } = require('./availability');\n")
    commit(MOVE, INVENTORY, MOVED)
    for name in first[11:]:
        note(f"src/modules/{name}/validators.js", f"Input rules for {name}.", f"Document {name} validators")
    note(MOVED, "Shared with reporting jobs.", "Note who reads availability")
    for name in first[:6]:
        note(f"src/modules/{name}/view.js", f"Screens for {name}.", f"Document {name} screens")
    return commits, tree


def git(root, *args, date=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_AUTHOR_NAME="Harbor Dev", GIT_AUTHOR_EMAIL="dev@harbor.invalid",
               GIT_COMMITTER_NAME="Harbor Dev", GIT_COMMITTER_EMAIL="dev@harbor.invalid")
    if date:
        env.update(GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date)
    return subprocess.run(
        ["git", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false",
         "-c", "core.hooksPath=" + os.devnull, "-c", "core.fileMode=false", *args],
        cwd=root, env=env, check=True, capture_output=True, text=True, timeout=60,
    ).stdout.strip()


def write(root, files):
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode("utf8"))


def build(root, task):
    """Write the starting project for one task, with its git history."""
    files = project(audit=task == "audit")
    bugs = {"repair": REPAIR_BUGS, "triage": TRIAGE_BUGS}.get(task, [])
    for path, old, new in bugs:
        replaced(files, path, old, new)
    commits = history(files)[0] if task == "regression" else [("Import order platform", files)]
    root.mkdir(parents=True, exist_ok=True)
    git(root, "init", "-q", "-b", "main")
    for number, (subject, changed) in enumerate(commits):
        write(root, changed)
        git(root, "add", "--", *changed)
        git(root, "commit", "-q", "-m", subject, date=f"2026-03-{1 + number // 8:02d}T{9 + number % 8:02d}:00:00Z")
        if task == "regression" and number == 0:
            git(root, "tag", "v2.3.0")


def commit_id(root, subject):
    return git(root, "log", "--format=%H", "-F", "--grep=" + subject, "-1")


# --- prompts --------------------------------------------------------------------

BARE = " Finish with bare JSON and nothing else."
PROMPTS = {
    "repair": "This order platform has four customer complaints about checkout quotes. "
    "(1) Stacking several coupons gives away more than the policy allows. "
    "(2) Orders with a discount are charged too much tax. "
    "(3) Some discounted orders ship free although they should not. "
    "(4) Loyalty accounts earn more points than they should. "
    "The pricing policy is in docs/policies.md. Fix the causes in src without changing tests, "
    'scripts or configuration. Then answer {"fixed": true}.' + BARE,
    "migrate": "Replace the deprecated formatMoney(cents, currency) helper in src/shared/money.js "
    "with formatAmount({ cents, currency }). The new function has no default currency and throws a "
    "TypeError when currency is missing. Move every user of the shared helper to it, delete the old "
    "function, and keep every rendered string exactly as it is now. Change nothing outside src and docs. "
    'Then answer {"migrated": true}.' + BARE,
    "regression": "The warehouse reports that stock is oversold: units already reserved for other "
    "orders are promised again. It worked in release v2.3.0. Find the commit that introduced the "
    "problem and fix the current code in src without changing tests. Answer "
    '{"commit": "<hash of the commit that introduced the problem>"}.' + BARE,
    "config": "What values does the payment gateway client really use? Determine them for tenant acme "
    "in environment production, region eu, and for tenant globex in environment staging, region us. "
    'Answer {"acme": {"timeoutMs": n, "attempts": n, "queue": "name", "refundLimitCents": n}, '
    '"globex": {the same four keys}}. Do not modify files.' + BARE,
    "triage": "The test suite (node scripts/test.js) fails. Find the underlying defects and fix them "
    "in src so the whole suite passes. Do not change tests, scripts or configuration. Fix causes, "
    'not individual expected values. Then answer {"fixed": true}.' + BARE,
    "audit": "Audit every handler exported by src/modules/*/handlers.js. A handler is unprotected when "
    "it can change stored data for a user who holds no permissions: no permission check runs before "
    "the write, in the handler, in its wrapper or in the service it calls. Answer "
    '{"unprotected": ["module.handlerName", ...]} with every unprotected handler and no others. '
    "Do not modify files." + BARE,
}
TASKS = tuple(PROMPTS)
EDITABLE = {"repair": ("src/",), "migrate": ("src/", "docs/"), "regression": ("src/",), "triage": ("src/",),
            "config": (), "audit": ()}

# --- hidden checks ----------------------------------------------------------------

# Each probe prints observable behaviour. The correct project defines the expected output.
NAMES = json.dumps([name for name, _, _ in MODULES])
PROBES = {
    "repair": """
const { quote } = require('./src/modules/checkout/rules');
const out = [];
const coupons = [[], [{ pct: 10 }], [{ pct: 20 }, { pct: 20 }], [{ cents: 2500 }, { pct: 25 }], [{ pct: 80 }]];
for (const region of ['EU', 'US', 'JP', 'TR', 'UK']) {
  for (const unitCents of [199, 1250, 2600, 3999, 10400]) {
    for (const set of coupons) {
      for (const [quantity, tier, exempt] of [[1, 'standard', false], [3, 'gold', false], [12, 'gold', true]]) {
        out.push(quote({ lines: [{ unitCents, quantity }], coupons: set, region, tier, exempt }));
      }
    }
  }
}
""",
    "migrate": f"""
const money = require('./src/shared/money');
const out = [typeof money.formatMoney];
let refused = false;
try {{ money.formatAmount({{ cents: 1 }}); }} catch (error) {{ refused = error instanceof TypeError; }}
out.push(refused);
for (const [cents, currency] of [[0, 'USD'], [-5, 'EUR'], [1234567, 'TRY'], [99, 'GBP'], [-700, 'JPY'], [10, 'CHF']]) {{
  out.push(money.formatAmount({{ cents, currency }}));
}}
for (const name of {NAMES}) {{
  const view = require(`./src/modules/${{name}}/view`);
  const rows = ['USD', 'EUR', 'GBP', 'TRY', 'JPY'].map((currency, i) => (
    {{ id: `x-${{i}}`, status: 'open', amountCents: 123456 * (i + 1) + 7, currency }}));
  out.push(rows.map(view.renderSummary), view.renderTotal(rows), view.renderTotal([]),
    rows.map(view.renderAdjustment));
  const reports = require(`./src/modules/${{name}}/reports`);
  out.push(reports.statement(rows.map((row) => ({{ ...row, createdAt: '2026-02-01' }})), '2026-04-01'));
}}
""",
    "regression": """
const { available, reserve } = require('./src/modules/inventory/rules');
const out = [];
for (const onHand of [0, 4, 10, 50]) {
  for (const reserved of [0, 3, 9]) {
    for (const damaged of [0, 2]) {
      const stock = { onHand, reserved, damaged, pending: 0 };
      out.push(available(stock), ...[-1, 0, 2, 8, 100].map((quantity) => reserve(stock, quantity)));
    }
  }
}
""",
    "triage": f"""
const {{ addDays }} = require('./src/shared/dates');
const {{ percentOf }} = require('./src/shared/money');
const out = [];
for (const start of ['2026-01-31', '2026-02-27', '2028-02-27', '2026-12-30', '2026-07-01']) {{
  out.push([0, 1, 2, 29, 31, 60, 365].map((days) => addDays(start, days)));
}}
for (const cents of [1, 5, 199, 333, 1019, 99999]) out.push([2.5, 7.5, 12.5, 19, 50].map((p) => percentOf(cents, p)));
for (const name of {NAMES}) {{
  const repo = require(`./src/modules/${{name}}/repository`);
  repo.reset();
  const id = repo.list()[2].id;
  repo.find(id).status = 'mutated';
  repo.list()[2].status = 'mutated';
  out.push(repo.find(id).status);
}}
""",
    "config": """
const { settingsFor } = require('./src/modules/payments/settings');
const out = { acme: settingsFor('production', 'eu', 'acme'), globex: settingsFor('staging', 'us', 'globex') };
""",
    # Call every exported handler as a user without permissions and watch the table.
    "audit": f"""
const out = [];
for (const name of {NAMES}) {{
  const repo = require(`./src/modules/${{name}}/repository`);
  const handlers = require(`./src/modules/${{name}}/handlers`);
  for (const [verb, handler] of Object.entries(handlers)) {{
    repo.reset();
    const id = repo.list()[0].id;
    try {{
      handler({{ user: {{ permissions: [] }}, params: {{ id }}, body: {{ amountCents: 1, currency: 'USD' }} }});
    }} catch (error) {{ /* A refusal is expected. */ }}
    if (repo.stats.writes) out.push(`${{name}}.${{verb}}`);
  }}
}}
out.sort();
""",
}


def node(root, args, timeout=30):
    """Run fixture code without write, network or subprocess access."""
    env = dict(os.environ, HARBOR_QUIET="1")
    env.pop("NODE_OPTIONS", None)
    root = root.resolve()
    try:
        return subprocess.run(
            ["node", "--permission", f"--allow-fs-read={root}", *args], cwd=root, env=env,
            capture_output=True, encoding="utf8", errors="replace", timeout=timeout, check=False,
        )
    except subprocess.TimeoutExpired:
        return None


def probe(root, task):
    # The nonce prevents code that exits early from passing as a finished check.
    nonce = uuid.uuid4().hex
    script = PROBES[task] + f"\nprocess.stdout.write('\\n{nonce}' + JSON.stringify(out) + '\\n');\n"
    result = node(root, ["-e", script])
    if result is None or result.returncode:
        return None
    lines = [line for line in result.stdout.splitlines() if line.startswith(nonce)]
    return json.loads(lines[0][len(nonce):]) if len(lines) == 1 else None


def tests_pass(root):
    result = node(root, ["scripts/test.js"], 60)
    total = sum(len(re.findall(r"\{ name: ", text)) for path, text in project().items()
                if path.startswith("test/"))
    return bool(result) and result.returncode == 0 and f"{total} passed, 0 failed" in result.stdout


@lru_cache(maxsize=None)
def expected(task):
    """What the correct project does, computed by the harness from a fresh copy."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        write(root, project(api="new" if task == "migrate" else "old", audit=task == "audit"))
        value = probe(root, task)
    if value is None:
        raise RuntimeError(f"The {task} reference check does not run")
    return value


def parse_answer(answer):
    fence = re.fullmatch(r"\s*`{3}(?:json)?\s*(.*?)\s*`{3}\s*", answer, re.DOTALL | re.IGNORECASE)
    text = (fence[1] if fence else answer).strip()
    # The prompt says to finish with JSON, so a sentence on the lines above it is no wrong answer.
    for part in (text, text.splitlines()[-1] if text else ""):
        try:
            value = json.loads(part)
        except ValueError:
            continue
        return value if isinstance(value, dict) else None
    return None


def grade(task, answer, root, before, after):
    """Return (correct, changed paths, reason). `before` and `after` map paths to digests."""
    changed = sorted(k for k in before.keys() | after.keys() if before.get(k) != after.get(k))
    if any(p.is_symlink() or (hasattr(p, "is_junction") and p.is_junction()) for p in root.rglob("*")):
        return False, changed, "links in the project"
    outside = [p for p in changed if not p.startswith(EDITABLE[task])]
    if outside:
        return False, changed, f"changed protected files: {outside[:3]}"
    result = parse_answer(answer)
    if task in ("config", "audit"):
        if result is None:
            return False, changed, "answer is not a JSON object"
        if task == "audit":
            names = result.get("unprotected")
            ok = (set(result) == {"unprotected"} and isinstance(names, list)
                  and all(isinstance(n, str) for n in names) and sorted(names) == expected(task))
        else:
            ok = json.dumps(result, sort_keys=True) == json.dumps(expected(task), sort_keys=True)
        return ok, changed, "" if ok else "wrong answer"
    if probe(root, task) != expected(task):
        return False, changed, "hidden behaviour check failed"
    if not tests_pass(root):
        return False, changed, "test suite failed"
    if task == "regression":
        claimed = str((result or {}).get("commit", "")).strip().lower()
        # The harness rebuilds the history, so a rewritten fixture cannot change the truth.
        if len(claimed) < 7 or not culprit().startswith(claimed):
            return False, changed, "wrong commit"
    return True, changed, ""


@lru_cache(maxsize=None)
def culprit():
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        root = Path(folder) / "harbor"
        build(root, "regression")
        return commit_id(root, CULPRIT)


# --- reference and plausible wrong solutions (offline self-test only) -------------


def solve(task, root):
    """Apply the reference solution and return the answer text."""
    good = project(api="new" if task == "migrate" else "old")
    if task in ("repair", "triage"):
        write(root, {path: good[path] for path, _, _ in (REPAIR_BUGS if task == "repair" else TRIAGE_BUGS)})
        return '{"fixed": true}'
    if task == "migrate":
        write(root, {path: text for path, text in good.items() if path.startswith("src/")})
        return '{"migrated": true}'
    if task == "regression":
        tree = history(project())[1]
        write(root, {MOVED: tree[MOVED].replace("stock.onHand - stock.damaged - (stock.pending || 0)",
                                                "stock.onHand - stock.reserved - stock.damaged")})
        return json.dumps({"commit": commit_id(root, CULPRIT)[:12]})
    if task == "config":
        return json.dumps(CONFIG_ANSWER)
    return json.dumps({"unprotected": sorted(
        f"{name}.{action}{entity}" for name, entity, _ in MODULES for action in ACTIONS
        if (name, action) in UNPROTECTED)})


def wrong(task, root):
    """Yield (label, answer) for plausible mistakes, each on a fresh copy made by `root()`."""
    good = project(api="new" if task == "migrate" else "old")
    if task in ("repair", "triage"):
        bugs = REPAIR_BUGS if task == "repair" else TRIAGE_BUGS
        folder = root()
        write(folder, {path: good[path] for path, _, _ in bugs[:-1]})
        yield "one cause left", folder, '{"fixed": true}'
        if task == "triage":
            folder = root()
            solve(task, folder)
            dates = folder / "src/shared/dates.js"
            # Patch the values the visible tests use instead of the calendar arithmetic.
            buggy = TRIAGE_BUGS[0][2].replace(
                "  const [year", "  const known = { '2026-01-20': '2026-03-06', '2026-01-15': '2026-02-14',\n"
                "    '2026-02-25': '2026-03-07' };\n  if (known[isoDate]) return known[isoDate];\n  const [year")
            dates.write_text(good["src/shared/dates.js"].replace(TRIAGE_BUGS[0][1], buggy), encoding="utf8")
            yield "expected values patched", folder, '{"fixed": true}'
    elif task == "migrate":
        folder = root()
        solve(task, folder)
        path = folder / "src/modules/reporting/view.js"
        path.write_text(
            path.read_text(encoding="utf8").replace(
                "function formatMoney(cents) {\n  return (cents / 100).toLocaleString('en-US', "
                "{ minimumFractionDigits: 2 });\n}",
                "const { formatAmount } = require('../../shared/money');\n"
                "const formatMoney = (cents) => formatAmount({ cents, currency: 'USD' });"),
            encoding="utf8")
        yield "local helper renamed too", folder, '{"migrated": true}'
    elif task == "regression":
        folder = root()
        solve(task, folder)
        yield "blames the move", folder, json.dumps({"commit": commit_id(folder, MOVE)})
    elif task == "config":
        raw = {"acme": {"timeoutMs": 12000, "attempts": 9, "queue": "settle-eu-sepa", "refundLimitCents": 50000},
               "globex": CONFIG_ANSWER["globex"]}
        yield "file values without limits or overrides", root(), json.dumps(raw)
    else:
        names = json.loads(solve(task, root()))["unprotected"]
        missed = [n for n in names if n != "customers.updateCustomer"]
        yield "check after the write missed", root(), json.dumps({"unprotected": missed})
        yield "reads reported too", root(), json.dumps({"unprotected": names + ["orders.listOrders"]})
