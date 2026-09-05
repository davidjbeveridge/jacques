#!/usr/bin/env node
// Local deterministic build step: no model, network, or host installation.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, readdirSync, lstatSync } from 'node:fs';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
if (args.some(a => a !== '--check') || args.length > 1) throw new Error('Usage: sync-skill-package.mjs [--check]');
const check = args.includes('--check');
const manifestPath = join(root, 'fixtures/plugin-distribution/v1/plugin-manifest.json');
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const names = JSON.parse(readFileSync(join(root, 'distribution/generic-skill-bundle/manifest.json'), 'utf8')).skills;
const plugin = join(root, 'plugins/interface-system-plugin');
const drift = [];
for (const name of names) {
  if (!/^[a-z][a-z0-9-]*$/.test(name)) throw new Error('Invalid skill name');
  for (const file of ['SKILL.md', 'uis-skill.yaml']) {
    const source = join(root, 'skills', name, file);
    const target = join(plugin, 'skills', name, file);
    if (!lstatSync(source).isFile() || !lstatSync(target).isFile()) throw new Error('Expected regular skill files');
    const content = readFileSync(source);
    if (!content.equals(readFileSync(target))) {
      drift.push(`skills/${name}/${file}`);
      if (!check) writeFileSync(target, content);
    }
  }
}
function files(dir, prefix = '') {
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const path = join(dir, entry.name), key = prefix + entry.name;
    if (entry.isSymbolicLink()) throw new Error('Symlinks are not package inputs');
    if (entry.isDirectory()) return files(path, `${key}/`);
    if (!entry.isFile()) throw new Error('Unsupported package input');
    return [key];
  }).sort();
}
const hashes = Object.fromEntries(files(plugin).map(path => [path, createHash('sha256').update(readFileSync(join(plugin, path))).digest('hex')]));
const expected = JSON.stringify({ ...manifest, files: hashes }, null, 2) + '\n';
if (readFileSync(manifestPath, 'utf8') !== expected) {
  drift.push('plugin-manifest.json');
  if (!check) writeFileSync(manifestPath, expected);
}
if (check && drift.length) {
  console.error(`Package drift: ${drift.join(', ')}`);
  process.exitCode = 1;
} else console.log(`${check ? 'Checked' : 'Synchronized'} ${names.length} skills; ${drift.length} differences.`);
