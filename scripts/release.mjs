#!/usr/bin/env node
// Explicit local release tooling. It uses GitHub only when `publish` is requested.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  cpSync, existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync,
} from 'node:fs';
import { arch, platform, tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const releasePath = join(root, 'release.json');
const cargoPath = join(root, 'Cargo.toml');
const pluginPath = join(root, 'plugins/jacques-plugin/.codex-plugin/plugin.json');
const studioPath = join(root, 'studio/presentation-studio/package.json');
const studioLockPath = join(root, 'studio/presentation-studio/package-lock.json');
const mcpCorpusPath = join(root, 'fixtures/mcp-conformance/v1/corpus.json');
const versionPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(alpha|beta)\.([1-9]\d*))?$/;
const channelRank = { alpha: 0, beta: 1, stable: 2 };

function fail(message) { throw new Error(`Release refused: ${message}`); }
function run(command, args, options = {}) {
  const output = execFileSync(command, args, { cwd: root, encoding: 'utf8', ...options });
  return typeof output === 'string' ? output.trim() : '';
}
function status(command, args) {
  return spawnSync(command, args, { cwd: root, stdio: 'ignore' }).status === 0;
}
function parseVersion(value) {
  const match = versionPattern.exec(value);
  if (!match) fail(`invalid semantic version '${value}'`);
  return {
    value,
    major: Number(match[1]),
    minor: Number(match[2]),
    patch: Number(match[3]),
    channel: match[4] ?? 'stable',
    sequence: Number(match[5] ?? 0),
  };
}
function formatVersion({ major, minor, patch, channel, sequence }) {
  const base = `${major}.${minor}.${patch}`;
  return channel === 'stable' ? base : `${base}-${channel}.${sequence}`;
}
function releaseConfig() {
  let config;
  try { config = JSON.parse(readFileSync(releasePath, 'utf8')); } catch { fail('release.json is not valid JSON'); }
  if (!config || Object.keys(config).length !== 1 || typeof config.version !== 'string') {
    fail('release.json must contain exactly one version field');
  }
  return parseVersion(config.version);
}
function readCargoVersion() {
  const match = /^version = "([^"]+)"$/m.exec(readFileSync(cargoPath, 'utf8'));
  if (!match) fail('Cargo.toml has no workspace version');
  return match[1];
}
function sourceVersions() {
  const plugin = JSON.parse(readFileSync(pluginPath, 'utf8'));
  const studio = JSON.parse(readFileSync(studioPath, 'utf8'));
  const lock = JSON.parse(readFileSync(studioLockPath, 'utf8'));
  return [readCargoVersion(), plugin.version, studio.version, lock.packages?.['']?.version];
}
export function assertVersionSources(version) {
  if (sourceVersions().some(value => value !== version)) fail(`source versions must all equal ${version}`);
}
export function nextVersion(currentValue, bump, channel) {
  const current = parseVersion(currentValue);
  if (!['prerelease', 'patch', 'minor', 'major'].includes(bump)) fail(`unknown bump '${bump}'`);
  if (!Object.hasOwn(channelRank, channel)) fail(`unknown release channel '${channel}'`);
  let next;
  if (bump === 'major') next = { major: current.major + 1, minor: 0, patch: 0, channel, sequence: channel === 'stable' ? 0 : 1 };
  else if (bump === 'minor') next = { major: current.major, minor: current.minor + 1, patch: 0, channel, sequence: channel === 'stable' ? 0 : 1 };
  else if (bump === 'patch') next = {
    major: current.major,
    minor: current.minor,
    patch: current.channel === 'stable' ? current.patch + 1 : current.patch,
    channel,
    sequence: channel === 'stable' ? 0 : 1,
  };
  else {
    if (current.channel === 'stable') fail('a stable release requires a patch, minor, or major bump before another prerelease');
    if (channelRank[channel] < channelRank[current.channel]) fail('release channels cannot go backwards');
    next = {
      major: current.major,
      minor: current.minor,
      patch: current.patch,
      channel,
      sequence: channel === current.channel ? current.sequence + 1 : 1,
    };
  }
  return formatVersion(next);
}
function writeJson(path, value) { writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`); }
function replaceCargoVersion(version) {
  const before = readFileSync(cargoPath, 'utf8');
  const after = before.replace(/^version = "[^"]+"$/m, `version = "${version}"`);
  if (before === after) fail('could not update the workspace version');
  writeFileSync(cargoPath, after);
}
function replaceMcpCorpusVersion(beforeVersion, afterVersion) {
  const corpus = JSON.parse(readFileSync(mcpCorpusPath, 'utf8'));
  let replaced = 0;
  for (const scenario of corpus.scenarios ?? []) for (const response of scenario.expected ?? []) {
    const serverInfo = response?.result?.serverInfo;
    if (serverInfo?.name === 'jacques-mcp' && serverInfo.version === beforeVersion) {
      serverInfo.version = afterVersion;
      replaced += 1;
    }
  }
  if (replaced === 0) fail(`MCP transcript corpus does not contain version ${beforeVersion}`);
  writeJson(mcpCorpusPath, corpus);
}
function prepare(args) {
  if (args.length !== 4 || args[0] !== '--bump' || args[2] !== '--channel') {
    fail('usage: release.mjs prepare --bump prerelease|patch|minor|major --channel alpha|beta|stable');
  }
  const previousVersion = releaseConfig().value;
  assertVersionSources(previousVersion);
  const version = nextVersion(previousVersion, args[1], args[3]);
  replaceCargoVersion(version);
  const plugin = JSON.parse(readFileSync(pluginPath, 'utf8'));
  plugin.version = version;
  writeJson(pluginPath, plugin);
  const studio = JSON.parse(readFileSync(studioPath, 'utf8'));
  studio.version = version;
  writeJson(studioPath, studio);
  const lock = JSON.parse(readFileSync(studioLockPath, 'utf8'));
  if (!lock.packages?.['']) fail('Studio package lock has no root package');
  lock.packages[''].version = version;
  writeJson(studioLockPath, lock);
  replaceMcpCorpusVersion(previousVersion, version);
  writeJson(releasePath, { version });
  run('node', ['scripts/sync-skill-package.mjs'], { stdio: 'inherit' });
  run('cargo', ['check', '-p', 'jacques-cli'], { stdio: 'inherit' });
  assertVersionSources(version);
  console.log(`Prepared Jacques v${version}. Commit these version files, then publish from main.`);
}
function requireCleanMain() {
  if (run('git', ['branch', '--show-current']) !== 'main') fail('publish only runs from main');
  if (!status('git', ['diff', '--quiet']) || !status('git', ['diff', '--cached', '--quiet'])) fail('working tree is not clean');
  run('git', ['fetch', 'origin', 'main', '--tags'], { stdio: 'inherit' });
  if (run('git', ['rev-parse', 'HEAD']) !== run('git', ['rev-parse', 'origin/main'])) fail('local main does not match origin/main');
}
function hostTarget() {
  const key = `${platform()}/${arch()}`;
  const targets = { 'darwin/arm64': 'aarch64-apple-darwin', 'darwin/x64': 'x86_64-apple-darwin' };
  if (!targets[key]) fail(`no native release bundle target for ${key}`);
  return targets[key];
}
function sha256(path) { return createHash('sha256').update(readFileSync(path)).digest('hex'); }
function buildBundle(version) {
  run('cargo', ['build', '--locked', '--release', '-p', 'jacques-cli'], { stdio: 'inherit' });
  const binary = join(root, 'target/release/jacques');
  if (!existsSync(binary)) fail('release binary was not built');
  if (run(binary, ['--version']) !== `jacques ${version}`) fail('release binary version does not match source version');
  const target = hostTarget();
  const stem = `jacques-v${version}-${target}`;
  const stage = mkdtempSync(join(tmpdir(), 'jacques-release-'));
  const bundle = join(stage, stem);
  const archive = join(stage, `${stem}.tar.gz`);
  try {
    mkdirSync(join(bundle, 'bin'), { recursive: true });
    cpSync(binary, join(bundle, 'bin/jacques'));
    cpSync(join(root, 'skills'), join(bundle, 'skills'), { recursive: true });
    mkdirSync(join(bundle, 'scripts'), { recursive: true });
    mkdirSync(join(bundle, 'distribution/generic-skill-bundle'), { recursive: true });
    cpSync(join(root, 'scripts/install-local.mjs'), join(bundle, 'scripts/install-local.mjs'));
    cpSync(join(root, 'scripts/skill-files.mjs'), join(bundle, 'scripts/skill-files.mjs'));
    cpSync(join(root, 'distribution/generic-skill-bundle/manifest.json'), join(bundle, 'distribution/generic-skill-bundle/manifest.json'));
    cpSync(join(root, 'LICENSE'), join(bundle, 'LICENSE'));
    writeFileSync(join(bundle, 'INSTALL.md'), `# Jacques ${version}\n\nThis bundle contains a native ${target} executable and the seven Jacques skills.\n\nInstall with:\n\n\`node scripts/install-local.mjs --binary bin/jacques\`\n\nUse \`--skills-dir /path/to/project/.codex/skills\` for a project-local skill installation.\n`);
    run('tar', ['-C', stage, '-czf', archive, stem], { stdio: 'inherit' });
    writeFileSync(`${archive}.sha256`, `${sha256(archive)}  ${basename(archive)}\n`);
    return { stage, archive, checksum: `${archive}.sha256`, target };
  } catch (error) {
    rmSync(stage, { recursive: true, force: true });
    throw error;
  }
}
function publish() {
  requireCleanMain();
  const version = releaseConfig().value;
  assertVersionSources(version);
  const tag = `v${version}`;
  const head = run('git', ['rev-parse', 'HEAD']);
  const existingTag = status('git', ['rev-parse', '--verify', '--quiet', `refs/tags/${tag}`]);
  if (existingTag && run('git', ['rev-parse', `${tag}^{}`]) !== head) fail(`${tag} already points to another commit`);
  run('bash', ['scripts/validate-foundation.sh'], { stdio: 'inherit' });
  const bundle = buildBundle(version);
  try {
    if (!existingTag) {
      run('git', ['tag', '-a', tag, head, '-m', `Jacques ${tag}`]);
      run('git', ['push', 'origin', `refs/tags/${tag}`], { stdio: 'inherit' });
    }
    const repo = run('git', ['config', '--get', 'remote.origin.url']).replace(/^git@github.com:/, '').replace(/\.git$/, '');
    const notes = join(bundle.stage, 'notes.md');
    writeFileSync(notes, `Jacques ${tag}\n\nNative ${bundle.target} release bundle with the Jacques executable and seven skills. SHA-256 checksum is attached.\n`);
    if (status('gh', ['release', 'view', tag, '--repo', repo])) {
      run('gh', ['release', 'upload', tag, bundle.archive, bundle.checksum, '--repo', repo, '--clobber'], { stdio: 'inherit' });
    } else {
      const args = ['release', 'create', tag, bundle.archive, bundle.checksum, '--repo', repo, '--verify-tag', '--title', `Jacques ${tag}`, '--notes-file', notes];
      if (version.includes('-')) args.push('--prerelease');
      run('gh', args, { stdio: 'inherit' });
    }
    console.log(`Published ${tag} from ${head}.`);
  } finally {
    rmSync(bundle.stage, { recursive: true, force: true });
  }
}
function main() {
  const [command, ...args] = process.argv.slice(2);
  if (command === 'prepare') prepare(args);
  else if (command === 'publish' && args.length === 0) publish();
  else fail('usage: release.mjs prepare ... | publish');
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
