import test from 'node:test';
import assert from 'node:assert/strict';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const repo = fileURLToPath(new URL('..', import.meta.url));
const installer = fileURLToPath(new URL('./install-local.mjs', import.meta.url));
const run = (root, binary) => spawnSync(process.execPath, [installer, '--prefix', join(root, 'prefix'), '--skills-dir', join(root, 'skills'), '--binary', binary], { encoding: 'utf8' });
function fixture() {
  const root = mkdtempSync(join(tmpdir(), 'jacques-local-install-'));
  const binary = join(root, 'fake-jacques');
  writeFileSync(binary, '#!/bin/sh\nprintf fake\n');
  chmodSync(binary, 0o755);
  return { root, binary };
}
function installedFiles(root) {
  const files = [join(root, 'prefix/bin/jacques'), join(root, 'prefix/.jacques-local-install.json'), join(root, 'skills/.jacques-local-install.json')];
  for (const name of ['jacques', 'jacques-bootstrap', 'jacques-design', 'jacques-plan', 'jacques-implement', 'jacques-evolve', 'jacques-review']) {
    files.push(join(root, 'skills', name, 'SKILL.md'), join(root, 'skills', name, 'jacques-skill.yaml'));
  }
  return files;
}

test('installs the binary and seven real fixture skills', () => {
  const { root, binary } = fixture();
  const result = run(root, binary);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(installedFiles(root).every(path => statSync(path).isFile()), true);
  assert.equal(statSync(join(root, 'prefix/bin/jacques')).mode & 0o111, 0o111);
  assert.equal(JSON.parse(readFileSync(join(root, 'prefix/.jacques-local-install.json'))).installer, 'jacques-local-installer');
});

test('repeating an install leaves bytes and mtimes unchanged', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const before = installedFiles(root).map(path => [readFileSync(path), statSync(path).mtimeMs]);
  assert.equal(run(root, binary).status, 0);
  installedFiles(root).forEach((path, i) => { assert.deepEqual(readFileSync(path), before[i][0]); assert.equal(statSync(path).mtimeMs, before[i][1]); });
});

test('updates an installer-owned unchanged binary', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  writeFileSync(binary, '#!/bin/sh\nprintf upgraded\n');
  assert.equal(run(root, binary).status, 0);
  assert.equal(readFileSync(join(root, 'prefix/bin/jacques'), 'utf8').includes('upgraded'), true);
});

test('restores a deleted managed file on reinstall', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const deleted = join(root, 'skills/jacques/SKILL.md');
  unlinkSync(deleted);
  const result = run(root, binary);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(statSync(deleted).isFile(), true);
});

test('refuses foreign and locally modified skill files without changing targets', () => {
  const { root, binary } = fixture();
  const foreign = join(root, 'skills/jacques/SKILL.md');
  awaitImportMkdir(root, 'skills/jacques');
  writeFileSync(foreign, 'foreign');
  const refused = run(root, binary);
  assert.notEqual(refused.status, 0);
  assert.equal(readFileSync(foreign, 'utf8'), 'foreign');
  const empty = fixture();
  mkdirSync(join(empty.root, 'skills/jacques-bootstrap'), { recursive: true });
  const emptyRefused = run(empty.root, empty.binary);
  assert.notEqual(emptyRefused.status, 0);
  assert.equal(statSync(join(empty.root, 'skills/jacques-bootstrap')).isDirectory(), true);
  const clean = fixture();
  assert.equal(run(clean.root, clean.binary).status, 0);
  const modified = join(clean.root, 'skills/jacques/SKILL.md');
  writeFileSync(modified, 'locally edited');
  const second = run(clean.root, clean.binary);
  assert.notEqual(second.status, 0);
  assert.equal(readFileSync(modified, 'utf8'), 'locally edited');
});

function awaitImportMkdir(root, path) {
  // Kept synchronous so each test has one deterministic process boundary.
  mkdirSync(join(root, path), { recursive: true });
}
