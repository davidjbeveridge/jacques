import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, renameSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { skillFiles } from './skill-files.mjs';

function fixture() {
  const root = mkdtempSync(join(tmpdir(), 'jacques-skill-files-'));
  const skill = join(root, 'skills', 'jacques');
  mkdirSync(join(skill, 'references', 'nested'), { recursive: true });
  writeFileSync(join(skill, 'SKILL.md'), 'skill');
  writeFileSync(join(skill, 'jacques-skill.yaml'), 'name: jacques');
  writeFileSync(join(skill, 'references', 'z.md'), 'z');
  writeFileSync(join(skill, 'references', 'nested', 'a.md'), 'a');
  return { root, skill };
}

test('skill inventory includes nested regular references in deterministic order', () => {
  const { root } = fixture();
  assert.deepEqual(skillFiles(root, 'jacques'), [
    'SKILL.md', 'jacques-skill.yaml', 'references/nested/a.md', 'references/z.md',
  ]);
});

test('skill inventory refuses reference symlinks', () => {
  const { root, skill } = fixture();
  symlinkSync(join(skill, 'references', 'z.md'), join(skill, 'references', 'linked.md'));
  assert.throws(() => skillFiles(root, 'jacques'), /Symlink is not a skill input/);
});

test('skill inventory refuses a references directory symlink', () => {
  const root = mkdtempSync(join(tmpdir(), 'jacques-skill-files-'));
  const skill = join(root, 'skills', 'jacques');
  mkdirSync(skill, { recursive: true });
  writeFileSync(join(skill, 'SKILL.md'), 'skill');
  writeFileSync(join(skill, 'jacques-skill.yaml'), 'name: jacques');
  symlinkSync(mkdtempSync(join(tmpdir(), 'jacques-refs-')), join(skill, 'references'));
  assert.throws(() => skillFiles(root, 'jacques'), /Symlink is not a skill input/);
});

test('skill inventory refuses a symlinked skill directory before traversal', () => {
  const { root, skill } = fixture();
  const external = `${skill}-external`;
  renameSync(skill, external);
  symlinkSync(external, skill);
  assert.throws(() => skillFiles(root, 'jacques'), /Expected regular skill directory/);
});
