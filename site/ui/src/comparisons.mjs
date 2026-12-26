import { readFileSync } from 'node:fs';
import { examples, exampleRows, matched } from '../../benchmark-examples.mjs';

const data = JSON.parse(readFileSync('public/assets/benchmark-data.json', 'utf8'));
const sources = [
  ['All measurements', '/benchmarks.html#matrix'],
  ['Raw JSON', '/assets/benchmark-data.json'],
  ['Benchmark method', 'https://github.com/bahadryalcn/bykit/blob/v' + data.bykitVersion + '/docs/benchmarks.md'],
];

function comparison(id, tool) {
  const example = examples.find(e => e.id === id && e.platform === 'windows');
  // Keep optional variants such as --tree and -f in the explorer only.
  const rows = matched(exampleRows(data, example).filter(row =>
    (row.tool === 'bykit' && row.baseline) || row.tool === tool), 'tokens');
  const [bykit, rival] = ['bykit', tool].map(name => {
    const pair = rows.filter(r => r.tool === name);
    if (pair.length !== 1 || pair[0].status !== 'complete' || !Number.isFinite(pair[0].medianMs)) {
      throw new Error('Expected one validated result for ' + name + ' on ' + id);
    }
    const [row] = pair;
    return { command: row.variant, tokens: row.tokens.toLocaleString('en-US'), ms: row.medianMs.toFixed(2) };
  });
  return { id, bykit, rival };
}

function task({ id, bykit, rival }, title, intro) {
  const metrics = [bykit, rival].map(row => [row.command, row.tokens, row.ms]);
  return { id, title, intro, metrics, links: sources,
    note: 'Windows Server 2025 on a GitHub-hosted runner. Total tokens include the command and its captured output, counted with o200k_base. They measure command output, not what an AI session costs. Median times include process startup. These measurements apply to this fixture.' };
}

const paths = comparison('local-paths', 'rtk');
const small = comparison('small', 'rg');
const search = comparison('search', 'rg');
const counts = comparison('local-counts', 'git');
const patch = comparison('local-patch', 'git');

export const comparisons = [
  {
    slug: 'bykit-vs-rtk', label: 'RTK', title: 'Bykit vs RTK for Git diffs and code search',
    description: 'Compare total tokens and median runtime for 60 changed paths. See why the RTK search runs are excluded from the full-result comparison.',
    lead: `For the same 60 paths, Bykit used ${paths.bykit.tokens} tokens and RTK used ${paths.rival.tokens}. Median times were ${paths.bykit.ms} ms for Bykit and ${paths.rival.ms} ms for RTK.`,
    sections: [
      task(paths, 'List 60 changed paths', 'Both commands returned the expected paths. Use this list to decide which files to inspect before reading a patch.'),
      {
        id: 'search', title: 'Can you use the result for a repository-wide rename?',
        intro: 'The search fixture contains 1,600 matches in 800 files. The three RTK variants in the Windows Agent tools suite failed the full-hit check. A short sample may help exploration, but it cannot establish that a rename covered every occurrence.',
        note: 'For the exact rows, select Agent tools and search for useTranslation in All measurements. The ripgrep comparison covers commands that passed the full-hit check.',
        links: [['Inspect results', '/benchmarks.html#matrix'], ['Compare ripgrep', '/bykit-vs-ripgrep.html'], ['RTK project', 'https://github.com/rtk-ai/rtk']],
      },
    ],
  },
  {
    slug: 'bykit-vs-ripgrep', label: 'ripgrep', title: 'Bykit vs ripgrep for full code search',
    description: 'Compare bykit find --all and rg -n on 80 and 1,600 matches. Both passed the hit check. See command tokens, output cost and median runtime.',
    lead: `Returning all 1,600 matches took ${search.bykit.tokens} tokens with Bykit and ${search.rival.tokens} with ripgrep. Median times were ${search.bykit.ms} ms for Bykit and ${search.rival.ms} ms for ripgrep.`,
    sections: [
      task(small, '80 matches in 40 files', 'For a local search you read in a terminal, start with rg -n. If a coding agent reads every hit, the repeated paths and line numbers also count against its context window.'),
      task(search, '1,600 matches in 800 files', 'Both commands located every expected useTranslation hit. Bykit groups matches by file. Use --all for an exhaustive list. The default preview has a different output limit and is excluded here.'),
    ],
  },
  {
    slug: 'bykit-vs-git-diff', label: 'Git diff', title: 'Bykit vs git diff for code review',
    description: 'See how Bykit and Git compare for change counts across 60 files and a single unified patch. Includes validated token counts and median wall times.',
    lead: `For a 60-file summary, Bykit used ${counts.bykit.tokens} tokens and Git used ${counts.rival.tokens}. For one complete patch, Bykit used ${patch.bykit.tokens} tokens and Git used ${patch.rival.tokens}.`,
    sections: [
      task(counts, 'Review change counts for 60 files', 'Start here to decide which files deserve a closer read. The check compares additions and deletions by file. A summary cannot show whether the changed code is correct.'),
      task(patch, 'Inspect one unified patch', 'For a line-by-line review, both commands returned the checked patch for the same file. The totals include the command and its output.'),
    ],
  },
];
