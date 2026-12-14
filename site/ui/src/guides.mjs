import { comparisons } from './comparisons.mjs';
import { sessions, version } from './commands.mjs';

const release = 'https://github.com/bahadryalcn/bykit';
const flow = [
  { click: 'header a[href="/commands.html"]' },
  { wait_text: 'Command reference' },
  { expect: 'selector=#context' },
];
const config = args => JSON.stringify({ mcpServers: { bykit: { command: 'bykit', args } } }, null, 2);
const ms = (rows, task) => rows.find(row => row.name === task).ms + ' ms';
const install = {
  id: 'install', title: 'How do I install Bykit for a coding agent?',
  intro: 'Bykit runs locally on Windows, macOS and Linux. The CLI is free under the MIT license. With Node.js 18 or newer, install from npm and check which commands your agent can use.',
  code: 'npm install -g bykit --allow-scripts=bykit\nbykit --version\nbykit capabilities --json',
  note: 'To try it without a global install, run npx -y bykit map --depth 2 in your project. In Bycoda, check the bundled binary first. Run bykit setup --dry-run to preview integration changes.',
  links: [['npm package', 'https://www.npmjs.com/package/bykit'], ['Native installers and Homebrew', '/#install'], ['Release files and checksums', release + '/releases/tag/v' + version]],
};

export const guides = [
  {
    slug: 'coding-agents',
    title: 'Code search and test failure diagnosis for AI coding agents',
    description: 'Use Bykit to trace a failed test to its source, read a single function, find affected tests and connect a read-only MCP server to your coding agent.',
    lead: 'Bykit gives a coding agent a short failure report and a path back to the full log. Start with a reported file and line when you have one. For a task without a stack trace, search by intent or symbol first.',
    sections: [
      install,
      {
        id: 'failures', title: 'How do I trace a failed test to the code?',
        intro: 'In a Node.js project with a test script, run the first command. On failure, replace test.log in the second command with the log path Bykit printed. Run it from the checkout that produced the error.',
        code: 'bykit run -- npm test\nbykit diagnose test.log --root .',
        note: 'The wrapper preserves the test exit code. Diagnose groups repeated locations and shows up to five lines of source per location for supported Rust, Python and JavaScript or TypeScript errors. If the parser misses a frame, inspect the original log.',
        links: [['Run a command', '/commands.html#run'], ['Read a saved log', '/commands.html#diagnose']],
      },
      {
        id: 'context', title: 'How do I read one function without sending the whole file?',
        intro: 'Try these commands at the root of the Bykit source checkout linked below. The first ranks snippets and local dependencies under an estimated token budget. The second reads the parser declaration without generated line numbers.',
        code: 'bykit context "actions_from_flow" src/page --max-tokens 110\nbykit read src/page/flow.rs --symbol actions_from_flow --no-line-numbers',
        note: 'Look for actions_from_flow in src/page/flow.rs. Drop --no-line-numbers to get locations for an edit. For a known literal, bykit find is a direct text search. Use a language server when precise type resolution matters.',
        links: [['Example source', release + '/blob/v' + version + '/src/page/flow.rs'], ['Read options', '/commands.html#read']],
      },
      {
        id: 'impact', title: 'Which tests could a change affect?',
        intro: 'In the same checkout, inspect likely call sites, then follow imports back from the file. After an edit, review which declarations changed.',
        code: 'bykit impact --symbol actions_from_flow src\nbykit impact src/page/flow.rs src\nbykit diff --semantic',
        note: 'Symbol matches are lexical and dependency edges are estimates. Review the patch with git diff for exact unstaged lines. In a project with configured checks, bykit check --affected runs checks selected from changes and related files. Uncertain changes can trigger the full suite.',
        links: [['Impact analysis', '/commands.html#impact'], ['Configure affected checks', release + '/blob/v' + version + '/docs/impact.md']],
      },
      {
        id: 'mcp', title: 'When should I use MCP instead of the CLI?',
        intro: 'Use the CLI for a single command or a script. For repeated lookups in an MCP client, use the read-only stdio server. This example uses the mcpServers JSON format. Start the client in your project with bykit on its PATH.',
        lang: 'json', code: config(['mcp']),
        note: 'Call bykit_batch to group independent reads and searches. For repeated shell reads, bykit daemon --stdio accepts a separate request protocol. It reads files afresh and exits after ten idle minutes by default.',
        links: [['MCP reference', '/commands.html#mcp'], ['PowerShell worker', release + '/blob/v' + version + '/experiments/daemon/README.md']],
      },
      {
        id: 'measurements', title: 'What did the code tests measure?',
        intro: 'On Windows x64, Bykit ' + version + ' took a median of ' + ms(sessions.probes, 'context') + ' to rank context and ' + ms(sessions.probes, 'diagnose') + ' to locate a test failure. Each task had five verified runs on a separate benchmark fixture. These timings cover different operations.',
        links: [['Task measurements and samples', '/benchmarks.html#sessions'], ['Fixture and checks', release + '/blob/v' + version + '/docs/feature-benchmarks.md']],
      },
    ],
  },
  {
    slug: 'browser-testing',
    title: 'Browser testing with Bykit CLI and MCP',
    description: 'Inspect controls with references, replay a JSON browser test with waits and assertions, or connect a coding agent to a persistent Chromium session over MCP.',
    lead: 'Use a named Bykit session to explore an unfamiliar page. Save a flow for a repeatable test. Use Browser MCP when an agent needs several turns in the same tab. All three use an installed Chrome, Edge or Chromium browser.',
    sections: [
      {
        id: 'references', title: 'How do I click a control by reference?',
        intro: 'With Bykit installed, open this site and inspect the header. Find the Commands link in the returned list. Replace @3 below with its current reference before running the second command.',
        code: 'bykit page https://bykit.bycoda.codes/ --session guide --interactive=header\nbykit page --session guide --click-ref "@3" --wait-text "Command reference" --expect "selector=#context" --summary\nbykit page --session guide --close',
        note: 'Use a fresh session name. Keep the same session and omit the URL when clicking a reference. Navigation invalidates old references. On a form that updates in place, use --changes with the same interactive scope to see which controls changed.',
        links: [['Page commands', '/commands.html#page'], ['Install Bykit', '#install']],
      },
      {
        id: 'flow', title: 'How do I make the browser check repeatable?',
        intro: 'Save this JSON as check-docs.json. The flow clicks the header link, waits for the new heading and checks for the context command on the destination page.',
        lang: 'json', code: JSON.stringify(flow, null, 2),
        run: 'bykit page https://bykit.bycoda.codes/ --flow check-docs.json --summary',
        note: 'A successful run completes all three steps. An expectation checks once. Wait for asynchronous content before asserting. The first failed step stops the flow. To check failure handling, change #context to #missing-command and expect a nonzero exit.',
        links: [['Flow syntax and limits', release + '/blob/v' + version + '/docs/page-flow.md']],
      },
      {
        id: 'mcp', title: 'How do I enable browser actions over MCP?',
        intro: 'The default bykit mcp server is read-only. Enable --browser only for a client you trust to navigate and interact with pages. Add this entry to a client that uses mcpServers JSON.',
        lang: 'json', code: config(['mcp', '--browser']),
        note: 'Call bykit_page with the arguments below to inspect the page. Use the same session on the next call. Close it with {"session":"guide","close":true}. Browser actions can change data on the site.',
        request: JSON.stringify({ session: 'guide', url: 'https://bykit.bycoda.codes/', output: 'interactive', scope: 'header' }, null, 2),
        links: [['Codex configuration and tool arguments', release + '/blob/v' + version + '/docs/browser-mcp.md']],
      },
      {
        id: 'measurements', title: 'How fast is a warm browser session?',
        intro: 'In a local invoice test on Windows x64, Bykit ' + version + ' ran three clicks with six checks. Median time across 12 runs per method was ' + ms(sessions.browser, 'CLI') + ' for three CLI calls, ' + ms(sessions.browser, 'Flow') + ' for one flow and ' + ms(sessions.browser, 'Browser MCP') + ' for one Browser MCP call.',
        note: 'Each run started in an open tab. Browser launch, navigation reset and MCP startup were excluded. The CLI also returned intermediate results. For cross-browser testing, keep a runner that covers every browser you support.',
        links: [['Browser timings and samples', '/benchmarks.html#sessions'], ['How the test works', release + '/blob/v' + version + '/docs/feature-benchmarks.md'], ['Desktop capture and annotation with byshoot', 'https://byshoot.bycoda.codes/en/']],
      },
      install,
    ],
  },
  ...comparisons.map(guide => ({ ...guide, sections: [...guide.sections, install] })),
];
