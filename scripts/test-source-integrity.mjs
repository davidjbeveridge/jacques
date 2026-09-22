#!/usr/bin/env node
import assert from 'node:assert/strict';
import { appendFileSync, cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { validateSourceIntegrity } from './validate-source-integrity.mjs';

const repositoryRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const sourceRelativePath = 'docs/JACQUES-SPEC.md';
const reconciliationRelativePath = 'docs/SOURCE-RECONCILIATION.md';

function copyFixture(label) {
  const root = mkdtempSync(join(tmpdir(), `jacques-source-integrity-${label}-`));
  cpSync(join(repositoryRoot, 'docs'), join(root, 'docs'), { recursive: true });
  return root;
}

function paths(root) {
  return {
    sourcePath: join(root, sourceRelativePath),
    reconciliationPath: join(root, reconciliationRelativePath),
  };
}

function rejects(label, mutation, pattern) {
  const root = copyFixture(label);
  try {
    const target = paths(root);
    mutation(target);
    assert.throws(() => validateSourceIntegrity(target), pattern);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const original = readFileSync(join(repositoryRoot, sourceRelativePath));
assert.deepEqual(validateSourceIntegrity(), {
  byteLength: original.byteLength,
  sha256: '92816e11f98e1358527cbf206abdf0f0508071a1abb05290d154f34af06c6e01',
});
assert.deepEqual(readFileSync(join(repositoryRoot, sourceRelativePath)), original, 'validator changed the authoritative source');

rejects('digest', ({ sourcePath }) => {
  const source = readFileSync(sourcePath);
  source[0] ^= 1;
  writeFileSync(sourcePath, source);
}, /SHA-256 does not match/);
rejects('length', ({ reconciliationPath }) => {
  const record = readFileSync(reconciliationPath, 'utf8').replace(/Checked-in byte length: [0-9,]+/, 'Checked-in byte length: 1');
  writeFileSync(reconciliationPath, record);
}, /byte length does not match/);
rejects('missing', ({ reconciliationPath }) => {
  const record = readFileSync(reconciliationPath, 'utf8').replace(/^- Checked-in SHA-256: .*\n/m, '');
  writeFileSync(reconciliationPath, record);
}, /exactly one checked-in byte length and SHA-256/);
rejects('duplicate', ({ reconciliationPath }) => {
  appendFileSync(reconciliationPath, '- Checked-in byte length: 106,412\n');
}, /exactly one checked-in byte length and SHA-256/);
rejects('format', ({ reconciliationPath }) => {
  const record = readFileSync(reconciliationPath, 'utf8').replace('`92816e11f98e1358527cbf206abdf0f0508071a1abb05290d154f34af06c6e01`', '`6156BA0AD729519012C4EB5B91169EA7D35AFD805AEFC043B775E8F6251A6A91`');
  writeFileSync(reconciliationPath, record);
}, /reconciliation metadata is malformed/);

process.stdout.write('source integrity tests passed\n');
