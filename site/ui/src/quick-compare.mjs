// An example ID pins the machine, suite, workload and scale. Use the default Bykit command.
export const comparisons = [
  ['Overview', [
    ['search', 'rg', '1,600 matches'],
    ['local-counts', 'git', 'Diff counts'],
    ['symbol', 'python', 'Read a method'],
    ['json', 'jq', 'Read JSON'],
    ['tables', 'sqlite', 'Count table rows'],
  ]],
  ['Search', [
    ['bgrep', 'bgrep', 'Literal search'],
    ['bgrep', 'rg', 'Literal search'],
    ['search', 'git', '1,600 matches'],
    ['small', 'rg', 'Find 80 matches'],
    ['small', 'git', 'Find 80 matches'],
  ]],
  ['Git', [
    ['local-counts', 'git', 'Diff counts'],
    ['local-patch', 'git', 'Read one patch'],
    ['local-paths', 'git', 'Changed paths'],
    ['local-paths', 'rtk', 'Changed paths'],
  ]],
  ['Data', [
    ['json', 'jq', 'Read JSON'],
    ['json', 'node', 'Read JSON'],
    ['json', 'python', 'Read JSON'],
    ['tables', 'sqlite', 'Count table rows'],
    ['sql', 'sqlite', '8 sessions'],
  ]],
];
