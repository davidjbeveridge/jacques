#!/usr/bin/env node
/** Deterministic regression and refusal checks for the bounded capture fixture. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  appendFileSync,
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { validateHtmlScreenshotEvidence } from './validate-html-screenshot-evidence.mjs';

const scriptPath = fileURLToPath(import.meta.url);
const repositoryRoot = resolve(dirname(scriptPath), '..');
const fixtureRoot = join(repositoryRoot, 'fixtures', 'html-screenshot-evidence');
const htmlPath = join('artifacts', 'local-capture.html');
const htmlDescriptorPath = join('design', 'html', 'local-capture.html.yaml');
const contractPath = join('design', 'html', 'local-capture.evidence.json');
const runnerPath = join(repositoryRoot, 'scripts', 'validate-html-screenshot-evidence.mjs');

function sourceDigest(root) {
  return `sha256:${createHash('sha256').update(readFileSync(join(root, htmlPath))).digest('hex')}`;
}

function copyFixture(label) {
  const root = mkdtempSync(join(tmpdir(), `jacques-html-screenshot-evidence-test-${label}-`));
  cpSync(fixtureRoot, root, { recursive: true });
  return root;
}

function updateDeclaredDigest(root) {
  const digest = sourceDigest(root);
  const descriptor = readFileSync(join(root, htmlDescriptorPath), 'utf8').replace(/sha256:[0-9a-f]{64}/, digest);
  writeFileSync(join(root, htmlDescriptorPath), descriptor);
  const contract = JSON.parse(readFileSync(join(root, contractPath), 'utf8'));
  contract.source.digest = digest;
  writeFileSync(join(root, contractPath), `${JSON.stringify(contract, null, 2)}\n`);
}

async function rejects(label, mutation, pattern) {
  const root = copyFixture(label);
  try {
    mutation(root);
    await assert.rejects(validateHtmlScreenshotEvidence({ fixtureRoot: root }), pattern);
  } finally {
    rmSync(root, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
  }
}

export async function testHtmlScreenshotEvidence() {
  const argumentRefusal = spawnSync(process.execPath, [runnerPath, 'unexpected-input'], {
    cwd: repositoryRoot,
    encoding: 'utf8',
  });
  assert.notEqual(argumentRefusal.status, 0, 'runner accepted an undeclared command-line input');
  assert.match(argumentRefusal.stderr, /usage: node scripts\/validate-html-screenshot-evidence\.mjs/);

  const before = sourceDigest(fixtureRoot);
  const evidence = await validateHtmlScreenshotEvidence();
  assert.equal(sourceDigest(fixtureRoot), before, 'capture changed the checked-in HTML source');
  assert.equal(existsSync(join(fixtureRoot, 'artifacts', 'local-capture.png')), false, 'capture wrote a screenshot into the checked-in fixture');
  assert.deepEqual(evidence.network, { loopbackRequests: 1, blockedRequests: 0 });
  assert.deepEqual(evidence.screenshot, {
    format: 'png',
    digest: evidence.screenshot.digest,
    width: 960,
    height: 640,
    repeatDigestMatch: true,
    descriptorValidated: true,
  });
  assert.match(evidence.screenshot.digest, /^sha256:[0-9a-f]{64}$/);

  await rejects('digest', (root) => {
    appendFileSync(join(root, htmlPath), '\n<!-- changed -->\n');
  }, /HTML descriptor validation rejected/);

  await rejects('dom', (root) => {
    const contract = JSON.parse(readFileSync(join(root, contractPath), 'utf8'));
    contract.dom.title = 'Unexpected title';
    writeFileSync(join(root, contractPath), `${JSON.stringify(contract, null, 2)}\n`);
  }, /Declared DOM facts did not match/);

  await rejects('network', (root) => {
    const source = readFileSync(join(root, htmlPath), 'utf8').replace('</head>', '<meta http-equiv="refresh" content="0;url=https://example.invalid/">\n  </head>');
    writeFileSync(join(root, htmlPath), source);
    updateDeclaredDigest(root);
  }, /Fixture page attempted a non-loopback request/);

  await rejects('viewport', (root) => {
    const contract = JSON.parse(readFileSync(join(root, contractPath), 'utf8'));
    contract.viewport.width = 961;
    writeFileSync(join(root, contractPath), `${JSON.stringify(contract, null, 2)}\n`);
  }, /viewport must be the fixed 960x640 scale-1 capture viewport/);

  return evidence;
}

async function main() {
  assert.equal(process.argv.length, 2, 'usage: node scripts/test-html-screenshot-evidence.mjs');
  await testHtmlScreenshotEvidence();
  process.stdout.write('HTML screenshot evidence fixture tests passed\n');
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main();
