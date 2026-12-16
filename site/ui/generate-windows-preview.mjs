import { readFile, writeFile } from 'node:fs/promises';

const load = async path => JSON.parse(await readFile(new URL(path, import.meta.url), 'utf8'));
const [replace, symbol, tree] = await Promise.all([
  load('../../target/replace-audit/pairs.json'),
  load('../../target/symbol-audit/windows.json'),
  load('../../target/tree-audit/windows.json'),
]);

const { os, machine, bykit, commit } = replace.environment;
const provenance = { os, machine, bykit, commit };
if (!os.startsWith('Windows') || !commit.endsWith(' + uncommitted changes')) {
  throw new Error('Expected a report from an unreleased Windows checkout');
}
for (const { environment } of [symbol, tree]) {
  if (Object.entries(provenance).some(([key, value]) => environment[key] !== value)) {
    throw new Error('Expected reports from the same unreleased Windows checkout');
  }
}

function comparison(id, small, large) {
  if (small.length !== large.length || !small.length ||
      small.some((row, index) => row.arm !== large[index].arm || row.base !== large[index].base)) {
    throw new Error(id + ': command arms differ across fixtures');
  }
  const metrics = ({ arm, eligible, median, total }) => {
    if (!eligible || !Number.isFinite(median) || median <= 0 || !Number.isSafeInteger(total) || total <= 0) {
      throw new Error(id + ': invalid measurement for ' + arm);
    }
    return { ms: Number((median * 1000).toFixed(2)), tokens: total };
  };
  return {
    id,
    rows: small.map((row, index) => ({
      arm: row.arm,
      baseline: row.base,
      small: metrics(row),
      large: metrics(large[index]),
    })),
  };
}

const groups = [
  comparison('rollback', replace.small.replace_pairs.rollback, replace.large.replace_pairs.rollback),
  comparison('direct', replace.small.replace_pairs.in_place, replace.large.replace_pairs.in_place),
  comparison('symbol', symbol.small.symbol, symbol.large.symbol),
  comparison('tree', tree.small.diff.filter(row => row.validation === 'paths'),
    tree.large.diff.filter(row => row.validation === 'paths')),
];
const snapshot = { ...provenance, groups };
await writeFile(new URL('./src/windows-preview.json', import.meta.url), JSON.stringify(snapshot, null, 2) + '\n');
