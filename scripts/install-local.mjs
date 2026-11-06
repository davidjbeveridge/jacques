#!/usr/bin/env node
// Deterministic local installer. It performs no network, cargo, or model work.
import { createHash } from 'node:crypto';
import { homedir } from 'node:os';
import {
  chmodSync, copyFileSync, existsSync, lstatSync, mkdirSync, readFileSync,
  renameSync, unlinkSync, writeFileSync,
} from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { skillFiles } from './skill-files.mjs';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const manifestPath = join(repo, 'distribution/generic-skill-bundle/manifest.json');
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const receiptName = '.jacques-local-install.json';
const binaryName = 'jacques';

function fail(message) { throw new Error(`Local install refused: ${message}`); }
function hash(path) { return createHash('sha256').update(readFileSync(path)).digest('hex'); }
function present(path) { try { lstatSync(path); return true; } catch (error) { if (error.code === 'ENOENT') return false; throw error; } }
function regular(path, label) {
  let stat;
  try { stat = lstatSync(path); } catch { fail(`${label} is missing: ${path}`); }
  if (!stat.isFile()) fail(`${label} must be a regular file: ${path}`);
  return stat;
}
function checkPathComponents(path, label) {
  const absolute = resolve(path);
  const parts = absolute.split(sep);
  let current = parts[0] || sep;
  if (parts.length > 1) current = join(current, parts[1]);
  // The first component may be an OS alias (macOS commonly exposes /var as a
  // symlink to /private/var). Managed roots and their descendants are checked.
  for (const part of parts.slice(2)) {
    if (!part) continue;
    current = join(current, part);
    try {
      const stat = lstatSync(current);
      if (stat.isSymbolicLink()) fail(`${label} contains a symlink: ${current}`);
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
  }
}
function ensureDir(path, label) {
  checkPathComponents(path, label);
  mkdirSync(path, { recursive: true });
}
function parseArgs(argv) {
  let prefix = join(homedir(), '.local');
  let skillsDir = join(homedir(), '.codex', 'skills');
  let binary = join(repo, 'target/debug/jacques');
  for (let i = 0; i < argv.length; i += 1) {
    const key = argv[i];
    if (!['--prefix', '--skills-dir', '--binary'].includes(key) || !argv[i + 1] || argv[i + 1].startsWith('--')) {
      fail('usage: install-local.mjs [--prefix PATH] [--skills-dir PATH] [--binary PATH]');
    }
    if (key === '--prefix') prefix = argv[++i];
    if (key === '--skills-dir') skillsDir = argv[++i];
    if (key === '--binary') binary = argv[++i];
  }
  return { prefix: resolve(prefix), skillsDir: resolve(skillsDir), binary: resolve(binary) };
}
function readReceipt(path) {
  if (!present(path)) return null;
  regular(path, 'receipt');
  try { return JSON.parse(readFileSync(path, 'utf8')); } catch { fail(`receipt is not valid JSON: ${path}`); }
}
function validateReceipt(receipt, binaryTarget, skills) {
  if (!receipt || receipt.installer !== 'jacques-local-installer' || receipt.schemaVersion !== 1
    || receipt.binary?.path !== binaryTarget || !receipt.skills) fail('installation receipt is invalid');
  const expected = skills.map(item => `${item.name}/${item.file}`).sort();
  const actual = Object.keys(receipt.skills).sort();
  const core = skills.filter(item => ['SKILL.md', 'jacques-skill.yaml'].includes(item.file)).map(item => `${item.name}/${item.file}`).sort();
  if (!core.every(key => Object.hasOwn(receipt.skills, key))
    || !actual.every(key => expected.includes(key))
    || Object.values(receipt.skills).some(value => !/^[a-f0-9]{64}$/.test(value))
    || !/^[a-f0-9]{64}$/.test(receipt.binary?.sha256 ?? '')) fail('installation receipt is invalid');
}
function ownedCurrent(target, receipt, key) {
  if (!receipt || receipt.installer !== 'jacques-local-installer' || receipt.schemaVersion !== 1) return false;
  const expected = key === 'binary' ? receipt.binary?.sha256 : receipt.skills?.[key];
  return typeof expected === 'string' && hash(target) === expected;
}
function stageCopy(source, target, mode) {
  const temp = `${target}.jacques-local-tmp-${process.pid}-${Math.random().toString(16).slice(2)}`;
  copyFileSync(source, temp);
  chmodSync(temp, mode);
  return temp;
}
function stageText(text, target, mode) {
  const temp = `${target}.jacques-local-tmp-${process.pid}-${Math.random().toString(16).slice(2)}`;
  writeFileSync(temp, text, { mode });
  chmodSync(temp, mode);
  return temp;
}
function main() {
  const { prefix, skillsDir, binary } = parseArgs(process.argv.slice(2));
  regular(binary, 'binary source');
  checkPathComponents(binary, 'binary source');
  const names = manifest.skills;
  if (!Array.isArray(names) || names.length !== 7 || names.some(name => !/^[a-z][a-z0-9-]*$/.test(name))) {
    fail('generic skill manifest is invalid');
  }
  const sources = [];
  for (const name of names) for (const file of skillFiles(repo, name)) {
    const source = join(repo, 'skills', name, file);
    regular(source, 'skill source');
    checkPathComponents(source, 'skill source');
    sources.push({ name, file, source, target: join(skillsDir, name, file) });
  }
  const binaryTarget = join(prefix, 'bin', binaryName);
  const binaryReceiptPath = join(prefix, receiptName);
  const skillsReceiptPath = join(skillsDir, receiptName);
  checkPathComponents(prefix, 'prefix');
  checkPathComponents(skillsDir, 'skills directory');
  for (const item of [{ target: binaryTarget, label: 'binary target' }, ...sources.map(x => ({ target: x.target, label: 'skill target' }))]) {
    checkPathComponents(dirname(item.target), `${item.label} parent`);
    if (present(item.target) && lstatSync(item.target).isSymbolicLink()) fail(`${item.label} is a symlink: ${item.target}`);
  }
  const binaryReceipt = readReceipt(binaryReceiptPath);
  const skillsReceipt = readReceipt(skillsReceiptPath);
  if (binaryReceipt) validateReceipt(binaryReceipt, binaryTarget, sources);
  if (skillsReceipt) validateReceipt(skillsReceipt, binaryTarget, sources);
  if (binaryReceipt && skillsReceipt && JSON.stringify(binaryReceipt) !== JSON.stringify(skillsReceipt)) fail('binary and skills receipts disagree');
  const prior = binaryReceipt || skillsReceipt;
  if (prefix === skillsDir) fail('prefix and skills directory must be different');
  for (const name of names) {
    const skillDir = join(skillsDir, name);
    if (present(skillDir)) {
      const stat = lstatSync(skillDir);
      if (!stat.isDirectory()) fail(`skill directory must be a directory: ${skillDir}`);
      if (!prior) fail(`refusing existing unrelated skill directory: ${skillDir}`);
    }
  }
  if (present(binaryTarget) && (!prior || !ownedCurrent(binaryTarget, prior, 'binary'))) fail(`refusing existing unrelated or modified binary: ${binaryTarget}`);
  for (const item of sources) {
    if (present(item.target)) {
      const key = `${item.name}/${item.file}`;
      if (!prior || !ownedCurrent(item.target, prior, key)) fail(`refusing existing unrelated or modified skill: ${item.target}`);
    }
  }
  const files = {};
  for (const item of sources) files[`${item.name}/${item.file}`] = hash(item.source);
  const receipt = { installer: 'jacques-local-installer', schemaVersion: 1, binary: { path: binaryTarget, sha256: hash(binary) }, skills: files };
  const receiptText = `${JSON.stringify(receipt, null, 2)}\n`;
  const allTargetsCurrent = present(binaryTarget) && hash(binaryTarget) === receipt.binary.sha256
    && sources.every(item => present(item.target) && hash(item.target) === receipt.skills[`${item.name}/${item.file}`]);
  if (binaryReceipt && skillsReceipt && allTargetsCurrent && JSON.stringify(binaryReceipt) === JSON.stringify(receipt)
    && readFileSync(binaryReceiptPath, 'utf8') === receiptText && readFileSync(skillsReceiptPath, 'utf8') === receiptText) {
    console.log(`Already installed jacques and ${names.length} skills; unchanged.`);
    return;
  }
  ensureDir(dirname(binaryTarget), 'binary target parent');
  ensureDir(skillsDir, 'skills directory');
  for (const item of sources) ensureDir(dirname(item.target), 'skill target parent');
  const staged = [];
  try {
    staged.push([stageCopy(binary, binaryTarget, lstatSync(binary).mode), binaryTarget]);
    for (const item of sources) staged.push([stageCopy(item.source, item.target, lstatSync(item.source).mode), item.target]);
    const receiptTemp = stageText(receiptText, binaryReceiptPath, 0o644);
    const skillsReceiptTemp = stageText(receiptText, skillsReceiptPath, 0o644);
    staged.push([receiptTemp, binaryReceiptPath], [skillsReceiptTemp, skillsReceiptPath]);
    for (const [temp, target] of staged) renameSync(temp, target);
  } finally {
    // A failed rename can leave staged files, but never remove an unrelated path.
    for (const [temp] of staged) if (existsSync(temp)) { try { unlinkSync(temp); } catch {} }
  }
  console.log(`Installed jacques and ${names.length} skills.`);
}
main();
