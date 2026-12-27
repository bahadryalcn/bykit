import { readFileSync } from 'node:fs';
const data = JSON.parse(readFileSync('public/assets/benchmark-data.json', 'utf8'));
const guide = readFileSync('public/llms.txt', 'utf8');
export const version = data.bykitVersion;
export const sessions = data.sessions;
export const groups = [
  ['Explore code', 'context map deps find read symbol inspect refs'],
  ['Change and review', 'impact edit replace mv diff history'],
  ['Diagnose failures', 'run diagnose check log'],
  ['Inspect data', 'json sql env'],
  ['Test a local app', 'http page shot port serve wait'],
  ['Connect an agent', 'batch mcp daemon setup init hook doctor update capabilities stats ask'],
].map(([title, names]) => ({ title, commands: names.split(' ').map(name => {
  const pattern = new RegExp('`bykit ' + name + '\\b([^`]+)?`');
  const line = guide.split('\n').find(s => s.startsWith('- `bykit ') && pattern.test(s));
  if (!line) throw new Error('Missing command in llms.txt: ' + name);
  return { name, usage: line.match(pattern)[0].slice(1,-1), description: line.split('`: ').at(-1).replaceAll('`',''),
    url: 'https://bykit.bycoda.codes/commands.html#' + name };
}) }));
