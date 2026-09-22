#!/usr/bin/env node
/** Validate the checked-in JACQUES source against its immutable reconciliation record. */
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repositoryRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const defaultSourcePath = join(repositoryRoot, 'docs', 'JACQUES-SPEC.md');
const defaultReconciliationPath = join(repositoryRoot, 'docs', 'SOURCE-RECONCILIATION.md');

function fail(message) {
  throw new Error(`source integrity: ${message}`);
}

function read(path, label) {
  try {
    return readFileSync(path);
  } catch {
    fail(`${label} is unavailable.`);
  }
}

function parseReconciliation(bytes) {
  const text = bytes.toString('utf8');
  if (!text.endsWith('\n') || text.includes('\r')) fail('reconciliation record has invalid line endings.');

  const lines = text.split('\n').slice(0, -1);
  const byteMatches = lines.filter((line) => /^- Checked-in byte length: /.test(line));
  const hashMatches = lines.filter((line) => /^- Checked-in SHA-256: /.test(line));
  if (byteMatches.length !== 1 || hashMatches.length !== 1) fail('reconciliation record must contain exactly one checked-in byte length and SHA-256.');

  const byteMatch = /^- Checked-in byte length: ([0-9][0-9,]*)$/.exec(byteMatches[0]);
  const hashMatch = /^- Checked-in SHA-256: `([0-9a-f]{64})`$/.exec(hashMatches[0]);
  if (!byteMatch || !hashMatch) fail('reconciliation metadata is malformed.');

  if (!/^(?:[0-9]+|[0-9]{1,3}(?:,[0-9]{3})+)$/.test(byteMatch[1])) fail('reconciliation byte length is invalid.');
  const expectedBytes = Number(byteMatch[1].replaceAll(',', ''));
  if (!Number.isSafeInteger(expectedBytes) || expectedBytes <= 0) fail('reconciliation byte length is invalid.');
  return { expectedBytes, expectedSha256: hashMatch[1] };
}

export function validateSourceIntegrity({ sourcePath = defaultSourcePath, reconciliationPath = defaultReconciliationPath } = {}) {
  const reconciliation = parseReconciliation(read(reconciliationPath, 'reconciliation record'));
  const source = read(sourcePath, 'authoritative source');
  const actualSha256 = createHash('sha256').update(source).digest('hex');
  if (source.byteLength !== reconciliation.expectedBytes) fail('authoritative source byte length does not match the reconciliation record.');
  if (actualSha256 !== reconciliation.expectedSha256) fail('authoritative source SHA-256 does not match the reconciliation record.');
  return { byteLength: source.byteLength, sha256: actualSha256 };
}

async function main() {
  if (process.argv.length !== 2) fail('usage: node scripts/validate-source-integrity.mjs');
  const result = validateSourceIntegrity();
  process.stdout.write(`source integrity validation passed (${result.byteLength} bytes, sha256:${result.sha256})\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main();
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}
