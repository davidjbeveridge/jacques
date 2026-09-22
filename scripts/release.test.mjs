import test from 'node:test';
import assert from 'node:assert/strict';
import { nextVersion } from './release.mjs';

test('increments a matching prerelease channel', () => {
  assert.equal(nextVersion('0.3.0-alpha.3', 'prerelease', 'alpha'), '0.3.0-alpha.4');
  assert.equal(nextVersion('0.3.0-alpha.3', 'prerelease', 'beta'), '0.3.0-beta.1');
});

test('promotes a prerelease and starts new semantic series', () => {
  assert.equal(nextVersion('0.3.0-alpha.3', 'prerelease', 'stable'), '0.3.0');
  assert.equal(nextVersion('0.3.0-alpha.3', 'minor', 'alpha'), '0.4.0-alpha.1');
  assert.equal(nextVersion('0.3.0', 'major', 'alpha'), '1.0.0-alpha.1');
  assert.equal(nextVersion('1.0.0', 'patch', 'stable'), '1.0.1');
});

test('rejects invalid releases and channel regressions', () => {
  assert.throws(() => nextVersion('0.3', 'minor', 'alpha'));
  assert.throws(() => nextVersion('0.3.0-beta.1', 'prerelease', 'alpha'));
  assert.throws(() => nextVersion('0.3.0', 'prerelease', 'alpha'));
  assert.throws(() => nextVersion('0.3.0-alpha.1', 'major', 'canary'));
});
