#!/usr/bin/env node
import { createHash } from 'node:crypto';
import {
  closeSync,
  constants,
  fstatSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { skillFiles } from './skill-files.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const maxFileBytes = 256 * 1024;
const maxTreeBytes = 1024 * 1024;
const canonicalSkills = [
  'jacques',
  'jacques-bootstrap',
  'jacques-design',
  'jacques-plan',
  'jacques-implement',
  'jacques-evolve',
  'jacques-review',
];

function fail(message) {
  throw new Error(`plugin distribution fixture: ${message}`);
}

function safeRelative(path) {
  if (!path || path.includes('\0') || path.startsWith('/') || path.includes('\\')) fail('unsafe path');
  const normalized = path.split('/');
  if (normalized.some((part) => !part || part === '.' || part === '..')) fail(`unsafe path '${path}'`);
  return path;
}

function absolute(path) {
  return join(root, safeRelative(path));
}

function assertNoFollow(path) {
  const full = resolve(path);
  const rootPrefix = `${root}${sep}`;
  if (!full.startsWith(rootPrefix)) fail(`path outside checkout '${path}'`);
  let current = root;
  for (const part of relative(root, full).split(sep)) {
    current = join(current, part);
    const entry = lstatSync(current);
    if (entry.isSymbolicLink()) fail(`symbolic link is forbidden: ${relative(root, current)}`);
  }
}

function safeRead(path) {
  if (typeof constants.O_NOFOLLOW !== 'number') fail('host lacks required no-follow file support');
  assertNoFollow(path);
  const stat = statSync(path);
  if (!stat.isFile() || stat.size > maxFileBytes) fail(`invalid bounded file '${relative(root, path)}'`);
  const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW);
  try {
    const afterOpen = fstatSync(fd);
    if (!afterOpen.isFile() || afterOpen.size !== stat.size) fail(`changed input '${relative(root, path)}'`);
    return readFileSync(fd);
  } finally {
    closeSync(fd);
  }
}

function json(path) {
  try {
    return JSON.parse(safeRead(path).toString('utf8'));
  } catch (error) {
    fail(`invalid JSON '${relative(root, path)}': ${error.message}`);
  }
}

function digest(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function regularFiles(directory) {
  assertNoFollow(directory);
  const found = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const child = join(directory, entry.name);
    if (entry.isSymbolicLink()) fail(`symbolic link is forbidden: ${relative(root, child)}`);
    if (entry.isDirectory()) found.push(...regularFiles(child));
    else if (entry.isFile()) found.push(child);
    else fail(`unsupported plugin entry '${relative(root, child)}'`);
  }
  return found.sort();
}

function assertEqual(actual, expected, label) {
  if (actual !== expected) fail(`${label}: expected '${expected}', got '${actual}'`);
}

function assertList(actual, expected, label) {
  if (!Array.isArray(actual) || actual.length !== expected.length || actual.some((value, index) => value !== expected[index])) {
    fail(`${label} is not canonical`);
  }
}

function runJacques(commandArguments) {
  const run = spawnSync('cargo', ['run', '--locked', '-q', '-p', 'jacques-cli', '--', ...commandArguments], {
    cwd: root,
    encoding: 'utf8',
    env: { PATH: process.env.PATH ?? '' },
    maxBuffer: maxFileBytes,
  });
  if (run.error || run.status !== 0) {
    const failure = run.error?.message ?? (run.stderr.trim() || `exit ${run.status}`);
    fail(`fixed CLI fixture command failed: ${failure}`);
  }
  try {
    return JSON.parse(run.stdout);
  } catch (error) {
    fail(`fixed CLI fixture emitted invalid JSON: ${error.message}`);
  }
}

function writeStaged(rootDirectory, relativePath, bytes) {
  const target = join(rootDirectory, safeRelative(relativePath));
  const targetPrefix = `${resolve(rootDirectory)}${sep}`;
  if (!resolve(target).startsWith(targetPrefix)) fail('staging path escaped');
  mkdirSync(dirname(target), { recursive: true, mode: 0o700 });
  writeFileSync(target, bytes, { mode: 0o600, flag: 'wx' });
}

function assertEvaluationMapping(mapping, expectedScenario, expectedRoutes) {
  assertEqual(mapping.scenario, expectedScenario, 'evaluation scenario');
  const bytes = safeRead(absolute(mapping.source));
  assertEqual(digest(bytes), mapping.sha256, `evaluation digest ${mapping.source}`);
  const source = bytes.toString('utf8');
  assertEqual(/entrySkill: jacques/.test(source), true, 'evaluation entry skill');
  assertEqual(/mutationAuthority: approved/.test(source), true, 'evaluation mutation authority');
  let previous = -1;
  for (const route of expectedRoutes) {
    const current = source.indexOf(`skill: ${route}`);
    assertEqual(current > previous, true, `evaluation route ${route}`);
    previous = current;
  }
}

const fixture = json(absolute('fixtures/plugin-distribution/v1/distribution.fixture.json'));
assertEqual(fixture.schemaVersion, 1, 'fixture schema version');
assertEqual(fixture.kind, 'jacques-plugin-distribution-fixture', 'fixture kind');
assertEqual(fixture.host, 'fixture-host', 'fixture host label');
assertEqual(fixture.plugin, 'plugins/jacques-plugin', 'fixture plugin path');
assertEqual(fixture.genericSkillSource, 'plugins/jacques-plugin/skills', 'generic source');
assertEqual(fixture.evaluationMappings.length, 2, 'evaluation mapping count');
assertEvaluationMapping(fixture.evaluationMappings[0], 'naive-ui-change', [
  'jacques-design', 'jacques-plan', 'jacques-implement', 'jacques-review',
]);
assertEvaluationMapping(fixture.evaluationMappings[1], 'system-adoption', canonicalSkills.slice(1));

const pluginRoot = absolute(fixture.plugin);
const manifest = json(absolute('fixtures/plugin-distribution/v1/plugin-manifest.json'));
assertEqual(manifest.schemaVersion, 1, 'plugin manifest schema version');
assertEqual(manifest.kind, 'jacques-plugin-manifest', 'plugin manifest kind');
assertEqual(manifest.plugin, fixture.plugin, 'plugin manifest path');
const declared = Object.keys(manifest.files).sort();
const actual = regularFiles(pluginRoot).map((path) => relative(pluginRoot, path).split(sep).join('/')).sort();
assertList(actual, declared, 'plugin file inventory');
let treeBytes = 0;
for (const path of declared) {
  const bytes = safeRead(join(pluginRoot, safeRelative(path)));
  treeBytes += bytes.length;
  if (treeBytes > maxTreeBytes) fail('plugin tree exceeds bound');
  assertEqual(digest(bytes), manifest.files[path], `digest ${path}`);
}

const pluginJson = json(join(pluginRoot, '.codex-plugin/plugin.json'));
const release = json(absolute('release.json'));
assertEqual(pluginJson.name, 'jacques-plugin', 'plugin name');
assertEqual(pluginJson.version, release.version, 'plugin version');
assertEqual(pluginJson.skills, './skills/', 'plugin skills path');
assertEqual(pluginJson.mcpServers, './.mcp.json', 'plugin MCP path');
assertList(pluginJson.interface.defaultPrompt, [
  'Help me adopt JACQUES in this repository.',
  'Plan a safe UI change with JACQUES.',
  'Review this interface change with JACQUES.',
], 'starter prompts');
const mcp = json(join(pluginRoot, '.mcp.json'));
assertEqual(JSON.stringify(mcp), JSON.stringify({ mcpServers: { jacques: { command: 'jacques-mcp', args: [] } } }), 'static MCP routing');

const generic = json(absolute('distribution/generic-skill-bundle/manifest.json'));
assertEqual(generic.schemaVersion, 1, 'generic manifest schema version');
assertEqual(generic.kind, 'jacques-generic-skill-distribution', 'generic manifest kind');
assertEqual(generic.source, fixture.genericSkillSource, 'generic manifest source');
assertList(generic.skills, canonicalSkills, 'generic skill list');
assertEqual(generic.hostEvidence, 'fixture-host-only', 'generic host evidence label');

for (const skill of canonicalSkills) {
  for (const filename of skillFiles(root, skill)) {
    const canonical = safeRead(absolute(`skills/${skill}/${filename}`));
    const packaged = safeRead(join(pluginRoot, `skills/${skill}/${filename}`));
    assertEqual(digest(packaged), digest(canonical), `canonical packaged ${skill}/${filename}`);
  }
}

const fixtureRoot = mkdtempSync(join(tmpdir(), 'jacques-plugin-fixture-'));
if (basename(fixtureRoot).startsWith('jacques-plugin-fixture-') === false) fail('unexpected fixture directory');
try {
  writeStaged(fixtureRoot, 'jacques.yaml', safeRead(absolute('fixtures/minimal/jacques.yaml')));
  for (const skill of canonicalSkills) {
    for (const filename of skillFiles(root, skill)) {
      writeStaged(fixtureRoot, `skills/${skill}/${filename}`, safeRead(join(pluginRoot, `skills/${skill}/${filename}`)));
    }
  }
  const discovery = runJacques(['skills', 'discover', '--workspace', fixtureRoot, '--json']);
  assertList(discovery.skills.map((skill) => skill.name).sort(), [...canonicalSkills].sort(), 'fixture-host discovery');
  assertEqual(discovery.skills.every((skill) => skill.report?.diagnostics?.length === 0), true, 'fixture-host descriptor validation');
  const workflow = runJacques(['skills', 'resolve', 'workflow.jacques', '--workspace', fixtureRoot, '--host', 'codex', '--json']);
  assertEqual(workflow.selected, 'jacques', 'fixture-host workflow resolution');
  const bootstrap = runJacques(['skills', 'resolve', 'implementation.bootstrap', '--workspace', fixtureRoot, '--host', 'codex', '--json']);
  assertEqual(bootstrap.selected, 'jacques-bootstrap', 'fixture-host specialist resolution');
} finally {
  rmSync(fixtureRoot, { recursive: true, force: true });
}

console.log('plugin distribution fixture passed (fixture-host evidence only)');
