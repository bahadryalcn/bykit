import { readFileSync } from 'node:fs';
import { examples, exampleRows, matched } from '../../benchmark-examples.mjs';

const data = JSON.parse(readFileSync('public/assets/benchmark-data.json', 'utf8'));
const sources = [
  ['All measurements', '/benchmarks.html#matrix'],
  ['Raw JSON', '/assets/benchmark-data.json'],
  ['Benchmark method', 'https://github.com/bahadryalcn/bykit/blob/v' + data.bykitVersion + '/docs/benchmarks.md'],
];

function task(id, tool, title, intro) {
  const example = examples.find(e => e.id === id && e.platform === 'windows');
  const rows = matched(exampleRows(data, example), 'tokens');
  const metrics = ['bykit', tool].map(name => {
    const pair = rows.filter(r => r.tool === name);
    if (pair.length !== 1 || !Number.isFinite(pair[0].medianMs)) {
      throw new Error('Expected one validated result for ' + name + ' on ' + id);
    }
    const [row] = pair;
    return [row.variant, row.tokens.toLocaleString('en-US'), row.medianMs.toFixed(2)];
  });
  return { id, title, intro, metrics, links: sources,
    note: 'Windows 11. Total tokens include the command and its captured output, counted with o200k_base. Median times include process startup. These measurements apply to this fixture.' };
}

export const comparisons = [
  {
    slug: 'bykit-vs-rtk', label: 'RTK', title: 'Bykit vs RTK for Git diffs and code search',
    description: 'Compare total tokens and median runtime for 60 changed paths. See why the RTK search runs are excluded from the full-result comparison.',
    lead: 'RTK used seven fewer tokens for the same 60 paths. Bykit returned them sooner. For a search that needs every match, check completeness before comparing token counts.',
    sections: [
      task('local-paths', 'rtk', 'List 60 changed paths', 'Both commands returned the expected paths. For an agent deciding which files to inspect next, the token difference here is small. Neither command returns the patch.'),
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
    lead: 'Bykit used fewer tokens for the same matches on both Windows fixtures. ripgrep finished sooner on the smaller search. On the larger search, median times differed by about 1% in Bykit’s favor.',
    sections: [
      task('small', 'rg', '80 matches in 40 files', 'For a local search you read in a terminal, start with rg -n. If a coding agent reads every hit, the repeated paths and line numbers also count against its context window.'),
      task('search', 'rg', '1,600 matches in 800 files', 'Both commands located every expected useTranslation hit. Bykit groups matches by file. Use --all for an exhaustive list. The default preview has a different output limit and is excluded here.'),
    ],
  },
  {
    slug: 'bykit-vs-git-diff', label: 'Git diff', title: 'Bykit vs git diff for code review',
    description: 'See how Bykit and Git compare for change counts across 60 files and a single unified patch. Includes validated token counts and median wall times.',
    lead: 'Bykit saved tokens on a change summary. Git used fewer tokens for the complete patch and finished sooner on both tasks.',
    sections: [
      task('local-counts', 'git', 'Review change counts for 60 files', 'Start here to decide which files deserve a closer read. The check compares additions and deletions by file. A summary cannot show whether the changed code is correct.'),
      task('local-patch', 'git', 'Inspect one unified patch', 'For a line-by-line review, both commands returned the checked patch for the same file. In this case keeping the native Git command costs less.'),
    ],
  },
];
