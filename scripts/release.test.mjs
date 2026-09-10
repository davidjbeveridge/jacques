import test from 'node:test';
import assert from 'node:assert/strict';
import { nextRelease } from './release.mjs';
const tag = (name, commit = 'old') => ({ name, commit });
const cfg = (series = '0.1', channel = 'alpha') => ({ series, channel });
test('first alpha and numeric increment', () => {
  assert.equal(nextRelease(cfg(), [], 'new'), 'v0.1.0-alpha.1');
  assert.equal(nextRelease(cfg(), [tag('v0.1.0-alpha.9'), tag('v0.1.0-alpha.10')], 'new'), 'v0.1.0-alpha.11');
});
test('retry preserves tag for exact commit', () => {
  assert.equal(nextRelease(cfg(), [tag('v0.1.0-alpha.2', 'new')], 'new'), 'v0.1.0-alpha.2');
});
test('minor and major start a new sequence', () => {
  assert.equal(nextRelease(cfg('0.2'), [tag('v0.1.0-alpha.4')], 'new'), 'v0.2.0-alpha.1');
  assert.equal(nextRelease(cfg('1.0'), [tag('v0.1.0-alpha.4')], 'new'), 'v1.0.0-alpha.1');
});
test('beta and stable promotion; stable patch increments', () => {
  assert.equal(nextRelease(cfg('0.1', 'beta'), [tag('v0.1.0-alpha.4')], 'new'), 'v0.1.0-beta.1');
  assert.equal(nextRelease(cfg('1.0', 'stable'), [tag('v1.0.0-beta.2')], 'new'), 'v1.0.0');
  assert.equal(nextRelease(cfg('1.0', 'stable'), [tag('v1.0.9')], 'new'), 'v1.0.10');
});
test('reject regressions, malformed tags/config and ambiguous retry', () => {
  assert.throws(() => nextRelease(cfg(), [tag('v1.0.0')], 'new'));
  assert.throws(() => nextRelease(cfg(), [tag('v0.1.0')], 'new'));
  assert.throws(() => nextRelease(cfg('01.0'), [], 'new'));
  assert.throws(() => nextRelease(cfg('0.1', 'wat'), [], 'new'));
  assert.throws(() => nextRelease(cfg(), [tag('vgarbage')], 'new'));
  assert.throws(() => nextRelease(cfg(), [tag('v0.1.0-alpha.1', 'new'), tag('v0.1.0-alpha.2', 'new')], 'new'));
});
