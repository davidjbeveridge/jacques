import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const pattern = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(alpha|beta)\.([1-9]\d*))?$/;
export function nextRelease(config, tags, sha) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(config.series)
      || !['alpha', 'beta', 'stable'].includes(config.channel)) throw Error('Invalid release.json');
  const releases = tags.map(({ name, commit }) => {
    const m = pattern.exec(name);
    if (!m) throw Error(`Unrecognized release tag: ${name}`);
    return { name, commit, major: +m[1], minor: +m[2], patch: +m[3], channel: m[4] || 'stable', n: +(m[5] || 0) };
  });
  const existing = releases.filter(t => t.commit === sha);
  if (existing.length > 1) throw Error('Multiple release tags on target commit');
  if (existing.length) return existing[0].name;
  const [major, minor] = config.series.split('.').map(Number);
  const rank = { alpha: 0, beta: 1, stable: 2 };
  for (const r of releases) {
    if (r.major > major || (r.major === major && r.minor > minor)) throw Error('Release series cannot go backwards');
    if (r.major === major && r.minor === minor && rank[r.channel] > rank[config.channel]) throw Error('Release channel cannot go backwards within a series');
  }
  const same = releases.filter(r => r.major === major && r.minor === minor && r.channel === config.channel);
  if (config.channel === 'stable') {
    const patch = same.length ? Math.max(...same.map(r => r.patch)) + 1 : 0;
    return `v${config.series}.${patch}`;
  }
  const n = same.length ? Math.max(...same.map(r => r.n)) + 1 : 1;
  return `v${config.series}.0-${config.channel}.${n}`;
}

const run = (cmd, args) => execFileSync(cmd, args, { encoding: 'utf8' }).trim();
export function publish() {
  if (process.env.GITHUB_REF !== 'refs/heads/main') throw Error('Releases run only on main');
  const sha = run('git', ['rev-parse', 'HEAD']);
  const main = run('git', ['rev-parse', 'origin/main']);
  if (sha !== main) { console.log('Superseded main commit; latest main run will release.'); return; }
  const names = run('git', ['tag', '--list', 'v*']).split('\n').filter(Boolean);
  const tags = names.map(name => ({ name, commit: run('git', ['rev-parse', `${name}^{}`]) }));
  // Foreign/diverged tags must not silently determine a main release.
  for (const tag of tags) run('git', ['merge-base', '--is-ancestor', tag.commit, sha]);
  const config = JSON.parse(readFileSync('release.json', 'utf8'));
  const tag = nextRelease(config, tags, sha);
  if (!names.includes(tag)) {
    run('git', ['config', 'user.name', 'github-actions[bot]']);
    run('git', ['config', 'user.email', '41898282+github-actions[bot]@users.noreply.github.com']);
    run('git', ['tag', '-a', tag, sha, '-m', `Jacques ${tag}`]);
    run('git', ['push', 'origin', `refs/tags/${tag}`]);
  }
  const repo = process.env.GITHUB_REPOSITORY;
  if (!repo) throw Error('GITHUB_REPOSITORY required');
  const releases = JSON.parse(run('gh', ['api', '--paginate', '--slurp', `repos/${repo}/releases?per_page=100`])).flat();
  if (releases.some(r => r.tag_name === tag)) { console.log(`${tag} already published`); return; }
  const prerelease = tag.includes('-');
  writeFileSync('/tmp/jacques-release-notes.md', `Source snapshot of main at ${sha}.\n\n${prerelease ? 'Development prerelease; not production certification.' : 'Stable source release.'}\n\nSee README.md for source installation and usage. The executable and entry skill are both jacques. No prebuilt or signed binaries are attached. See docs/BUILD-STATUS.md for verification boundaries.\n`);
  const args = ['release', 'create', tag, '--repo', repo, '--verify-tag', '--title', `Jacques ${tag}`, '--notes-file', '/tmp/jacques-release-notes.md', '--generate-notes'];
  if (prerelease) args.push('--prerelease');
  console.log(run('gh', args));
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) publish();
