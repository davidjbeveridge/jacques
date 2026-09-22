#!/usr/bin/env node
/* Emit or verify one deterministic Phase 4A receipt for a pinned fixture. */
import { createHash, randomBytes } from 'node:crypto';
import { lstatSync, readdirSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';

const root = resolve(dirname(new URL(import.meta.url).pathname), '..');
const targets = {
  'react-vite': {
    adapter: 'jacques/react', version: '0.1.0', surface: 'web', host: 'vite',
    platformCapabilities: { darwin: 'supported', linux: 'supported', win32: 'unsupported' },
    fixture: 'fixtures/react-vite-bindings',
    runner: 'scripts/validate-react-vite-ssr-fixture.sh',
    command: ['bash', 'scripts/validate-react-vite-ssr-fixture.sh'],
    closure: ['scripts/validate-react-vite-ssr-fixture.sh', 'scripts/validate-react-vite-ssr-fixture.mjs', 'scripts/validate-vite-keyboard-accessibility.mjs'],
  },
  'vue-vite': {
    adapter: 'jacques/vue', version: '0.1.0', surface: 'web', host: 'vite',
    platformCapabilities: { darwin: 'supported', linux: 'supported', win32: 'unsupported' },
    fixture: 'fixtures/vue-css-modules',
    runner: 'scripts/validate-vue-vite-ssr-fixture.sh',
    command: ['bash', 'scripts/validate-vue-vite-ssr-fixture.sh'],
    closure: ['scripts/validate-vue-vite-ssr-fixture.sh', 'scripts/validate-vue-vite-ssr-fixture.mjs', 'scripts/validate-vite-keyboard-accessibility.mjs'],
  },
  'solid-vite': {
    adapter: 'jacques/solid', version: '0.1.0', surface: 'web', host: 'vite',
    platformCapabilities: { darwin: 'supported', linux: 'supported', win32: 'unsupported' },
    fixture: 'fixtures/solid-css-modules',
    runner: 'scripts/validate-solid-vite-ssr-fixture.sh',
    command: ['bash', 'scripts/validate-solid-vite-ssr-fixture.sh'],
    closure: ['scripts/validate-solid-vite-ssr-fixture.sh', 'scripts/validate-solid-vite-ssr-fixture.mjs', 'scripts/validate-vite-keyboard-accessibility.mjs'],
  },
  'svelte-vite': {
    adapter: 'jacques/svelte', version: '0.1.0', surface: 'web', host: 'vite',
    platformCapabilities: { darwin: 'supported', linux: 'supported', win32: 'unsupported' },
    fixture: 'fixtures/svelte-css-modules',
    runner: 'scripts/validate-svelte-vite-ssr-fixture.sh',
    command: ['bash', 'scripts/validate-svelte-vite-ssr-fixture.sh'],
    closure: ['scripts/validate-svelte-vite-ssr-fixture.sh', 'scripts/validate-svelte-vite-ssr-fixture.mjs', 'scripts/validate-vite-keyboard-accessibility.mjs'],
  },
  'tauri-react': {
    adapter: 'jacques/tauri', version: '0.1.0', surface: 'desktop', host: 'macos-tauri-webview',
    platformCapabilities: { darwin: 'supported', linux: 'unsupported', win32: 'unsupported' },
    fixture: 'fixtures/tauri-react-static',
    runner: 'scripts/validate-tauri-react-runtime-fixture.mjs',
    command: ['node', 'scripts/validate-tauri-react-runtime-fixture.mjs'],
    closure: ['scripts/validate-tauri-react-runtime-fixture.mjs'],
    deviations: [
      { requirement: 'browser-dom-accessibility-tree', reason: 'bounded native host exposes macOS AX/native state rather than a Chromium DOM AX tree' },
      { requirement: 'native-live-region-observation', reason: 'macOS AX does not expose the polite live-region node/text; authored role/live/atomic contract is statically checked while native AX verifies the control state' },
      { requirement: 'native-shell-runtime', reason: 'native app/WebView build and interaction are verified instead of web SSR/hydration' },
    ],
  },
};
const commonProbeNames = [
  'semantic-token-variant-state',
  'controlled-toggle-input-retention',
  'child-slot-event',
  'css-modules-frame',
  'keyboard-accessible-control',
  'keyboard-enter',
  'keyboard-space',
];
const excludedFixtureDirectories = new Set(['node_modules', 'dist', 'target']);
const MAX_FIXTURE_FILES = 512;
const MAX_FIXTURE_BYTES = 16 * 1024 * 1024;
const MAX_RECEIPT_BYTES = 256 * 1024;
const MAX_RUNTIME_OUTPUT_BYTES = 4 * 1024 * 1024;
const runtimeResultPrefix = 'JACQUES_PHASE_4A_RUNTIME_RESULT ';

const sha256 = (bytes) => `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
const comparePaths = (left, right) => left < right ? -1 : left > right ? 1 : 0;
function fail(message, code = 1) {
  console.error(message);
  process.exit(code);
}
function fixedPath(relative) {
  if (typeof relative !== 'string' || !relative || relative.startsWith('/') || relative.includes('\\') || relative.includes('//')
    || relative.split('/').some((part) => part === '' || part === '.' || part === '..')) {
    throw new Error(`unsafe repository-relative path: ${relative}`);
  }
  return join(root, relative);
}
function assertNoSymlinkParents(relative) {
  const parts = relative.split('/');
  let current = root;
  for (const part of parts) {
    current = join(current, part);
    if (lstatSync(current).isSymbolicLink()) throw new Error(`symlink is not allowed in fixed input: ${relative}`);
  }
}
function fixtureTreeFiles(fixtureRoot) {
  const files = [];
  let totalBytes = 0;
  function walk(relative) {
    const absolute = fixedPath(relative);
    const stat = lstatSync(absolute);
    if (stat.isSymbolicLink()) throw new Error(`symlink is not allowed in fixture tree: ${relative}`);
    if (!stat.isDirectory()) throw new Error(`fixture root is not a directory: ${relative}`);
    for (const name of readdirSync(absolute).sort(comparePaths)) {
      const child = `${relative}/${name}`;
      const childStat = lstatSync(fixedPath(child));
      if (childStat.isSymbolicLink()) throw new Error(`symlink is not allowed in fixture tree: ${child}`);
      if (childStat.isDirectory()) {
        if (!excludedFixtureDirectories.has(name)) walk(child);
        continue;
      }
      if (!childStat.isFile()) throw new Error(`unsupported fixture tree entry: ${child}`);
      const bytes = readFileSync(fixedPath(child));
      totalBytes += bytes.byteLength;
      if (files.length >= MAX_FIXTURE_FILES || totalBytes > MAX_FIXTURE_BYTES) throw new Error('fixture tree exceeds its fixed bound');
      files.push([child, bytes]);
    }
  }
  assertNoSymlinkParents(fixtureRoot);
  walk(fixtureRoot);
  return files;
}
function digestFiles(files) {
  const ordered = [...files].sort(([left], [right]) => comparePaths(left, right));
  return sha256(Buffer.concat(ordered.flatMap(([path, bytes]) => [Buffer.from(`${path}\0${bytes.byteLength}\0`), bytes, Buffer.from('\0')])));
}
function fixedFile(relative) {
  fixedPath(relative);
  assertNoSymlinkParents(relative);
  const stat = lstatSync(join(root, relative));
  if (stat.isSymbolicLink() || !stat.isFile()) throw new Error(`unsafe runner-closure input: ${relative}`);
  return [relative, readFileSync(join(root, relative))];
}
function runnerClosureDigest(config) {
  const files = [...new Set(config.closure)].map(fixedFile);
  return digestFiles(files);
}
function runtimeResult(target, runId) {
  return { schemaVersion: 'jacques-phase-4a-runtime-result/v1', target, runId, outcome: 'passed' };
}
function runtimeEvidence(config, target, runId, output) {
  if (config.platformCapabilities[process.platform] !== 'supported') {
    throw new Error(`runtime evidence is unavailable on unsupported host: ${process.platform}`);
  }
  if (Buffer.byteLength(output) > MAX_RUNTIME_OUTPUT_BYTES) throw new Error('runtime verifier output exceeds its fixed bound');
  const expectedResult = runtimeResult(target, runId);
  const expectedLine = `${runtimeResultPrefix}${JSON.stringify(expectedResult)}`;
  const markers = output.split(/\r?\n/).filter((line) => line.startsWith(runtimeResultPrefix));
  if (markers.length !== 1 || markers[0] !== expectedLine) {
    throw new Error('runtime verifier did not emit the expected bound result marker');
  }
  return {
    result: expectedResult,
    resultTranscriptSha256: sha256(Buffer.from(expectedLine)),
    hostPlatform: process.platform,
  };
}
function storedRuntimeEvidence(config, target, evidence) {
  if (!evidence || typeof evidence !== 'object' || Array.isArray(evidence)) {
    throw new Error('receipt runtime evidence is unavailable');
  }
  const { result, resultTranscriptSha256, hostPlatform } = evidence;
  if (!result || typeof result !== 'object' || Array.isArray(result) || typeof result.runId !== 'string' || !/^[a-f0-9]{32}$/.test(result.runId)) {
    throw new Error('receipt runtime result is invalid');
  }
  const expectedResult = runtimeResult(target, result.runId);
  if (JSON.stringify(result) !== JSON.stringify(expectedResult)) throw new Error('receipt runtime result is invalid');
  const expectedTranscriptSha256 = sha256(Buffer.from(`${runtimeResultPrefix}${JSON.stringify(expectedResult)}`));
  if (resultTranscriptSha256 !== expectedTranscriptSha256) throw new Error('receipt runtime transcript digest is invalid');
  if (!['darwin', 'linux', 'win32'].includes(hostPlatform) || config.platformCapabilities[hostPlatform] !== 'supported') {
    throw new Error('receipt runtime evidence host is not supported for target');
  }
  return { result: expectedResult, resultTranscriptSha256: expectedTranscriptSha256, hostPlatform };
}
function expected(config, target, inputDigest, runnerDigest, evidence) {
  const commonContract = Object.fromEntries(commonProbeNames.map((name) => [name, { status: 'passed' }]));
  return {
    schemaVersion: 'jacques-phase-4a-receipt/v1',
    kind: 'jacques-phase-4a-receipt',
    target,
    adapter: { id: config.adapter, version: config.version },
    surface: config.surface,
    fixture: { id: target, root: config.fixture, inputDigest },
    execution: {
      commandId: `phase-4a.receipt.${target}.v1`,
      command: config.command.join(' '),
      runner: config.runner,
      runnerSha256: runnerDigest,
      hostProfile: config.host,
      runtimeEvidence: evidence,
    },
    commonContract,
    keyboardCapability: 'supported',
    platformCapabilities: config.platformCapabilities,
    targetResult: { status: 'passed', verifier: config.runner },
    explicitDeviations: config.deviations ?? [],
    outcome: 'passed',
  };
}
function parseReceipt(relative) {
  fixedPath(relative);
  assertNoSymlinkParents(relative);
  const stat = lstatSync(join(root, relative));
  if (stat.isSymbolicLink() || !stat.isFile() || stat.size > MAX_RECEIPT_BYTES) throw new Error('receipt is unavailable or exceeds its fixed bound');
  let parsed;
  try { parsed = JSON.parse(readFileSync(join(root, relative), 'utf8')); } catch { throw new Error('receipt is not valid JSON'); }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) throw new Error('receipt must be a JSON object');
  return parsed;
}
function verify(target, receiptPath) {
  const config = targets[target];
  if (!config) fail('usage: run-phase-4a-receipt.mjs verify <target> <repo-relative-receipt>', 2);
  let receipt;
  try { receipt = parseReceipt(receiptPath); } catch (error) { fail(error.message); }
  let inputDigest;
  let runnerDigest;
  try {
    inputDigest = digestFiles(fixtureTreeFiles(config.fixture));
    runnerDigest = runnerClosureDigest(config);
  } catch (error) { fail(error.message); }
  let evidence;
  try { evidence = storedRuntimeEvidence(config, target, receipt.execution?.runtimeEvidence); } catch (error) { fail(error.message); }
  const expectedReceipt = expected(config, target, inputDigest, runnerDigest, evidence);
  if (JSON.stringify(receipt) !== JSON.stringify(expectedReceipt)) fail('receipt does not match the fixed target, inputs, runner closure, or required passed contract');
  process.stdout.write(`${JSON.stringify({ schemaVersion: 'jacques-phase-4a-receipt-verification/v1', kind: 'jacques-phase-4a-receipt-verification', target, outcome: 'verified' })}\n`);
}
const mode = process.argv[2];
if (mode === 'verify') {
  if (process.argv.length !== 5) fail('usage: run-phase-4a-receipt.mjs verify <target> <repo-relative-receipt>', 2);
  verify(process.argv[3], process.argv[4]);
} else {
  if (process.argv.length !== 3 || !targets[mode]) fail('usage: run-phase-4a-receipt.mjs <react-vite|vue-vite|solid-vite|svelte-vite|tauri-react>', 2);
  const config = targets[mode];
  let inputDigest;
  let runnerDigest;
  try {
    inputDigest = digestFiles(fixtureTreeFiles(config.fixture));
    runnerDigest = runnerClosureDigest(config);
  } catch (error) { fail(error.message); }
  const runId = randomBytes(16).toString('hex');
  const result = spawnSync(config.command[0], config.command.slice(1), {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, JACQUES_PHASE_4A_RUNTIME_RUN_ID: runId },
  });
  if (result.error || result.status !== 0) fail((result.stderr || result.stdout || result.error?.message || 'fixture verifier failed').trim());
  let evidence;
  try { evidence = runtimeEvidence(config, mode, runId, result.stdout || ''); } catch (error) { fail(error.message); }
  let finalInputDigest;
  let finalRunnerDigest;
  try {
    finalInputDigest = digestFiles(fixtureTreeFiles(config.fixture));
    finalRunnerDigest = runnerClosureDigest(config);
  } catch (error) { fail(error.message); }
  if (inputDigest !== finalInputDigest || runnerDigest !== finalRunnerDigest) {
    fail('fixture or runner closure changed while runtime evidence was being collected');
  }
  process.stdout.write(`${JSON.stringify(expected(config, mode, finalInputDigest, finalRunnerDigest, evidence))}\n`);
}
