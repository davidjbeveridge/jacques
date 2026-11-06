#!/usr/bin/env node
// Local deterministic build step: no model, network, or host installation.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, readdirSync, lstatSync, mkdirSync, rmSync } from 'node:fs';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { skillFiles } from './skill-files.mjs';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
if (args.some(a => a !== '--check') || args.length > 1) throw new Error('Usage: sync-skill-package.mjs [--check]');
const check = args.includes('--check');
const manifestPath = join(root, 'fixtures/plugin-distribution/v1/plugin-manifest.json');
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const names = JSON.parse(readFileSync(join(root, 'distribution/generic-skill-bundle/manifest.json'), 'utf8')).skills;
const plugin = join(root, 'plugins/jacques-plugin');
const drift = [];
const updates = [];
for (const directory of [join(root, 'plugins'), plugin, join(plugin, 'skills')]) {
  const stat = lstatSync(directory);
  if (stat.isSymbolicLink() || !stat.isDirectory()) throw new Error(`Expected regular package directory: ${directory}`);
}
for (const name of names) {
  if (!/^[a-z][a-z0-9-]*$/.test(name)) throw new Error('Invalid skill name');
  const desired = skillFiles(root, name);
  const pluginSkill = join(plugin, 'skills', name);
  const existing = lstatSync(pluginSkill, { throwIfNoEntry: false }) ? files(pluginSkill) : [];
  for (const file of [...new Set([...desired, ...existing])].sort()) {
    const source = join(root, 'skills', name, file);
    const target = join(plugin, 'skills', name, file);
    if (!desired.includes(file)) {
      drift.push(`skills/${name}/${file} (stale)`);
      updates.push({ target, remove: true });
      continue;
    }
    if (!lstatSync(source).isFile()) throw new Error('Expected regular skill files');
    const content = readFileSync(source);
    const targetStat = lstatSync(target, { throwIfNoEntry: false });
    if (targetStat && !targetStat.isFile()) throw new Error(`Expected regular package file: ${target}`);
    if (!targetStat || !content.equals(readFileSync(target))) {
      drift.push(`skills/${name}/${file}`);
      updates.push({ target, content });
    }
  }
}
function files(dir, prefix = '') {
  const stat = lstatSync(dir);
  if (stat.isSymbolicLink() || !stat.isDirectory()) throw new Error(`Expected regular package directory: ${dir}`);
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const path = join(dir, entry.name), key = prefix + entry.name;
    if (entry.isSymbolicLink()) throw new Error('Symlinks are not package inputs');
    if (entry.isDirectory()) return files(path, `${key}/`);
    if (!entry.isFile()) throw new Error('Unsupported package input');
    return [key];
  }).sort();
}
// Validate every source and destination before changing the generated package.
if (!check) for (const update of updates) {
  if (update.remove) rmSync(update.target);
  else {
    mkdirSync(dirname(update.target), { recursive: true });
    writeFileSync(update.target, update.content);
  }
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
