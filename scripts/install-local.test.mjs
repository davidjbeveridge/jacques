import test from 'node:test';
import assert from 'node:assert/strict';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, statSync, symlinkSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { skillFiles } from './skill-files.mjs';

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
    files.push(...skillFiles(repo, name).map(file => join(root, 'skills', name, file)));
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

test('upgrades a legacy core-only receipt and installs added references', () => {
  const sourceRefs = skillFiles(repo, 'jacques').filter(file => file.startsWith('references/'));
  assert.ok(sourceRefs.length > 0, 'Webflow references must be bundled');
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const receiptPath = join(root, 'skills/.jacques-local-install.json');
  const receipt = JSON.parse(readFileSync(receiptPath, 'utf8'));
  for (const key of Object.keys(receipt.skills)) if (key.includes('/references/')) {
    unlinkSync(join(root, 'skills', key));
    delete receipt.skills[key];
  }
  const text = `${JSON.stringify(receipt, null, 2)}\n`;
  writeFileSync(receiptPath, text);
  writeFileSync(join(root, 'prefix/.jacques-local-install.json'), text);
  const result = run(root, binary);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(sourceRefs.every(file => statSync(join(root, 'skills/jacques', file)).isFile()), true);
});

test('refuses modified reference resources and reference symlink targets', () => {
  const sourceRefs = skillFiles(repo, 'jacques').filter(file => file.startsWith('references/'));
  assert.ok(sourceRefs.length > 0, 'Webflow references must be bundled');
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const target = join(root, 'skills/jacques', sourceRefs[0]);
  writeFileSync(target, 'user edit');
  const result = run(root, binary);
  assert.notEqual(result.status, 0);
  assert.equal(readFileSync(target, 'utf8'), 'user edit');
  const linked = fixture();
  assert.equal(run(linked.root, linked.binary).status, 0);
  const linkedTarget = join(linked.root, 'skills/jacques', sourceRefs[0]);
  unlinkSync(linkedTarget);
  symlinkSync(linked.binary, linkedTarget);
  assert.notEqual(run(linked.root, linked.binary).status, 0);
});

test('adds a reference to a receipt that already owns other references', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const receipt = JSON.parse(readFileSync(join(root, 'skills/.jacques-local-install.json'), 'utf8'));
  const refs = Object.keys(receipt.skills).filter(key => key.includes('/references/'));
  assert.ok(refs.length > 1);
  unlinkSync(join(root, 'skills', refs[0]));
  delete receipt.skills[refs[0]];
  for (const directory of ['prefix', 'skills']) writeFileSync(join(root, directory, '.jacques-local-install.json'), `${JSON.stringify(receipt, null, 2)}\n`);
  const result = run(root, binary);
  assert.equal(result.status, 0, result.stderr);
  assert.ok(existsSync(join(root, 'skills', refs[0])));
});

test('legacy upgrade refuses an unowned reference before writing any targets', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  const receipt = JSON.parse(readFileSync(join(root, 'skills/.jacques-local-install.json'), 'utf8'));
  const refs = Object.keys(receipt.skills).filter(key => key.includes('/references/'));
  assert.ok(refs.length > 0);
  for (const key of refs) {
    unlinkSync(join(root, 'skills', key));
    delete receipt.skills[key];
  }
  for (const directory of ['prefix', 'skills']) writeFileSync(join(root, directory, '.jacques-local-install.json'), `${JSON.stringify(receipt, null, 2)}\n`);
  const collision = join(root, 'skills', refs[0]);
  writeFileSync(collision, 'unrelated local reference');
  const binaryBefore = readFileSync(join(root, 'prefix/bin/jacques'));
  writeFileSync(binary, '#!/bin/sh\nprintf newer\n');
  const result = run(root, binary);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /unrelated or modified skill/);
  assert.equal(readFileSync(collision, 'utf8'), 'unrelated local reference');
  assert.deepEqual(readFileSync(join(root, 'prefix/bin/jacques')), binaryBefore);
});

test('installed mode and specialist links resolve within the installed skill bundle', () => {
  const { root, binary } = fixture();
  assert.equal(run(root, binary).status, 0);
  for (const path of installedFiles(root).filter(path => path.endsWith('.md'))) {
    for (const match of readFileSync(path, 'utf8').matchAll(/\[[^\]]*\]\(([^)]+)\)/g)) {
      const link = match[1];
      if (/^(?:https?:|#)/.test(link)) continue;
      const target = resolve(dirname(path), link.split('#')[0]);
      assert.ok(target.startsWith(`${join(root, 'skills')}/`), `link escapes installed skills: ${link}`);
      assert.ok(existsSync(target), `missing installed link: ${path} -> ${link}`);
    }
  }
});

function awaitImportMkdir(root, path) {
  // Kept synchronous so each test has one deterministic process boundary.
  mkdirSync(join(root, path), { recursive: true });
}
