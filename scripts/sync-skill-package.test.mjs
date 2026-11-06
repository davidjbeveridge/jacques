import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, statSync, symlinkSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const repo = fileURLToPath(new URL('..', import.meta.url));
function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'jacques-package-sync-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const write = (path, content) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  };
  for (const script of ['sync-skill-package.mjs', 'skill-files.mjs']) {
    write(`scripts/${script}`, readFileSync(join(repo, 'scripts', script)));
  }
  write('distribution/generic-skill-bundle/manifest.json', JSON.stringify({ skills: ['jacques'] }));
  write('fixtures/plugin-distribution/v1/plugin-manifest.json', JSON.stringify({ schemaVersion: 1, files: {} }));
  write('skills/jacques/SKILL.md', 'mode entry\n');
  write('skills/jacques/jacques-skill.yaml', 'skill: jacques\n');
  write('skills/jacques/references/nested/cms.md', 'CMS guidance\n');
  write('plugins/jacques-plugin/.codex-plugin/plugin.json', '{}\n');
  mkdirSync(join(root, 'plugins/jacques-plugin/skills'), { recursive: true });
  const run = (...args) => spawnSync(process.execPath, [join(root, 'scripts/sync-skill-package.mjs'), ...args], { encoding: 'utf8' });
  return { root, write, run };
}

test('sync includes nested references and checks missing, changed and stale package resources', t => {
  const { root, write, run } = fixture(t);
  assert.notEqual(run('--check').status, 0);
  let result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.equal(run('--check').status, 0);
  const resource = join(root, 'plugins/jacques-plugin/skills/jacques/references/nested/cms.md');
  const before = statSync(resource).mtimeMs;
  assert.equal(run().status, 0);
  assert.equal(statSync(resource).mtimeMs, before);
  writeFileSync(resource, 'changed');
  assert.notEqual(run('--check').status, 0);
  assert.equal(run().status, 0);
  assert.equal(readFileSync(resource, 'utf8'), 'CMS guidance\n');
  unlinkSync(resource);
  assert.notEqual(run('--check').status, 0);
  assert.equal(run().status, 0);
  write('plugins/jacques-plugin/skills/jacques/references/stale.md', 'obsolete');
  assert.notEqual(run('--check').status, 0);
  result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.equal(run('--check').status, 0);
  const manifest = JSON.parse(readFileSync(join(root, 'fixtures/plugin-distribution/v1/plugin-manifest.json'), 'utf8'));
  assert.ok(manifest.files['skills/jacques/references/nested/cms.md']);
  assert.equal(manifest.files['skills/jacques/references/stale.md'], undefined);
});

test('sync refuses source and packaged directory symlinks before writes', t => {
  for (const relative of ['skills/jacques', 'plugins/jacques-plugin/skills/jacques', 'plugins/jacques-plugin/skills/jacques/references']) {
    const { root, run } = fixture(t);
    assert.equal(run().status, 0);
    const directory = join(root, relative);
    const external = join(root, `external-${relative.split('/').at(-1)}`);
    renameSync(directory, external);
    symlinkSync(external, directory);
    const manifestPath = join(root, 'fixtures/plugin-distribution/v1/plugin-manifest.json');
    const before = readFileSync(manifestPath);
    const result = run();
    assert.notEqual(result.status, 0);
    assert.deepEqual(readFileSync(manifestPath), before);
  }
});
