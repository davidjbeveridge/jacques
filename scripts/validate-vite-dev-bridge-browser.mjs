#!/usr/bin/env node
/**
 * Narrow, local Vite development-bridge smoke test.
 *
 * This intentionally has no browser-driver package dependency. It talks to a
 * locally launched Chromium-family executable over CDP and accepts only the
 * two checked-in fixture identities below.
 */
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const fixtureName = process.argv[2];
const fixtures = {
  'solid-css-modules': {
    bridge: '__JACQUES_SOLID_DEV_BRIDGE__',
    title: 'JACQUES Solid/Vite bindings fixture',
    rendered: 'JACQUES Solid/Vite fixture',
    snapshot: {
      schemaVersion: 'jacques-solid-dev-bridge/v1',
      adapter: { id: 'jacques/solid', version: '0.1.0' },
      surface: { id: 'web', family: 'solid', host: 'vite', root: 'src' },
      componentIds: ['AccountSummary', 'App', 'BehaviorBoundary'],
      presentation: {
        '--jacques-color-action-primary': '#0e7490',
        '--jacques-color-canvas': '#f7fafc',
        '--jacques-color-surface': '#ffffff',
        '--jacques-color-text-primary': '#102b3a',
        '--jacques-space-layout-compact': '16px',
        '--jacques-space-layout-default': '16px',
        '--jacques-typography-ui-family': 'Inter, ui-sans-serif, system-ui, sans-serif',
      },
    },
  },
  'svelte-css-modules': {
    bridge: '__JACQUES_SVELTE_DEV_BRIDGE__',
    title: 'JACQUES Svelte fixture',
    rendered: 'JACQUES Svelte/Vite fixture',
    snapshot: {
      schemaVersion: 'jacques-svelte-dev-bridge/v1',
      adapter: { id: 'jacques/svelte', version: '0.1.0' },
      surface: { id: 'web', family: 'svelte', host: 'vite', root: 'src' },
      componentIds: ['AccountSummary', 'App', 'BehaviorBoundary'],
      presentation: {
        '--jacques-color-action-primary': '#0e7490',
        '--jacques-color-canvas': '#f7fafc',
        '--jacques-color-surface': '#ffffff',
        '--jacques-color-text-primary': '#102b3a',
        '--jacques-space-layout-compact': '16px',
        '--jacques-space-layout-default': '16px',
        '--jacques-typography-ui-family': 'Inter, ui-sans-serif, system-ui, sans-serif',
      },
    },
  },
};

const fixture = fixtures[fixtureName];
if (!fixture) {
  throw new Error('usage: validate-vite-dev-bridge-browser.mjs <solid-css-modules|svelte-css-modules>');
}

const root = resolve(import.meta.dirname, '..');
const fixtureRoot = join(root, 'fixtures', fixtureName);
let vite;
let chrome;
let profile;

function sleep(ms) {
  return new Promise((resolveSleep) => setTimeout(resolveSleep, ms));
}

function browserExecutable() {
  if (process.env.JACQUES_CHROME_BIN && existsSync(process.env.JACQUES_CHROME_BIN)) {
    return process.env.JACQUES_CHROME_BIN;
  }
  const cache = join(homedir(), '.cache', 'puppeteer', 'chrome-headless-shell');
  const candidates = [];
  function collect(directory) {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) collect(path);
      if (entry.isFile() && (entry.name === 'chrome-headless-shell' || entry.name === 'chrome-headless-shell.exe')) {
        candidates.push(path);
      }
    }
  }
  if (existsSync(cache)) {
    collect(cache);
  }
  candidates.sort();
  if (candidates.length) return candidates.at(-1);
  throw new Error('No local Chromium executable found. Set JACQUES_CHROME_BIN to a Chromium-family executable.');
}

async function unusedPort() {
  const server = createServer();
  await new Promise((resolveListen, rejectListen) => {
    server.once('error', rejectListen);
    server.listen(0, '127.0.0.1', resolveListen);
  });
  const address = server.address();
  await new Promise((resolveClose) => server.close(resolveClose));
  if (!address || typeof address === 'string') throw new Error('Unable to reserve a local port.');
  return address.port;
}

async function waitFor(url, predicate, label) {
  let lastError;
  for (let attempt = 0; attempt < 100; attempt += 1) {
    try {
      const response = await fetch(url);
      const value = await predicate(response);
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await sleep(50);
  }
  throw new Error(`Timed out waiting for ${label}${lastError ? `: ${lastError.message}` : ''}`);
}

function cdp(url) {
  const socket = new WebSocket(url);
  let nextId = 0;
  const pending = new Map();
  const events = [];
  socket.addEventListener('message', ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const waiter = pending.get(message.id);
      if (!waiter) return;
      pending.delete(message.id);
      message.error ? waiter.reject(new Error(message.error.message)) : waiter.resolve(message.result);
      return;
    }
    events.push(message);
  });
  const opened = new Promise((resolveOpen, rejectOpen) => {
    socket.addEventListener('open', resolveOpen, { once: true });
    socket.addEventListener('error', () => rejectOpen(new Error('CDP socket failed to open.')), { once: true });
  });
  return {
    async ready() { await opened; },
    send(method, params = {}) {
      const id = ++nextId;
      return new Promise((resolveReply, rejectReply) => {
        pending.set(id, { resolve: resolveReply, reject: rejectReply });
        socket.send(JSON.stringify({ id, method, params }));
      });
    },
    events,
    close() { socket.close(); },
  };
}

async function evaluate(client, expression) {
  const result = await client.send('Runtime.evaluate', {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text || 'Page evaluation failed.');
  return result.result.value;
}

async function stop(child) {
  if (!child || child.exitCode !== null) return;
  child.kill('SIGTERM');
  await Promise.race([
    new Promise((resolveExit) => child.once('exit', resolveExit)),
    sleep(1_000),
  ]);
}

async function main() {
  const build = spawnSync('bash', [join(root, 'scripts', 'validate-vite-fixture.sh'), fixtureName], {
    cwd: root,
    stdio: 'inherit',
  });
  if (build.status !== 0) process.exit(build.status ?? 1);

  const install = spawnSync('npm', ['ci'], { cwd: fixtureRoot, stdio: 'inherit' });
  if (install.status !== 0) process.exit(install.status ?? 1);

  const vitePort = await unusedPort();
  const chromePort = await unusedPort();
  vite = spawn('npm', ['run', 'dev', '--', '--port', String(vitePort), '--strictPort'], {
    cwd: fixtureRoot,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let viteOutput = '';
  for (const stream of [vite.stdout, vite.stderr]) stream.on('data', (data) => { viteOutput += data; });
  await waitFor(`http://127.0.0.1:${vitePort}/`, (response) => response.ok, 'Vite development server');

  profile = join(tmpdir(), `jacques-${fixtureName}-chrome-${process.pid}`);
  chrome = spawn(browserExecutable(), [
    '--headless=new', '--no-first-run', '--no-default-browser-check',
    `--remote-debugging-port=${chromePort}`, `--user-data-dir=${profile}`, 'about:blank',
  ], { stdio: 'ignore' });
  const pages = await waitFor(
    `http://127.0.0.1:${chromePort}/json/list`,
    async (response) => {
      const value = await response.json();
      return Array.isArray(value) ? value : false;
    },
    'local Chromium CDP',
  );
  const page = pages.find((candidate) => candidate.type === 'page');
  if (!page?.webSocketDebuggerUrl) throw new Error('Local Chromium did not expose a page CDP target.');
  const client = cdp(page.webSocketDebuggerUrl);
  await client.ready();
  await client.send('Runtime.enable');
  await client.send('Log.enable');
  await client.send('Page.enable');
  await client.send('Page.navigate', { url: `http://127.0.0.1:${vitePort}/` });
  await sleep(800);

  const observed = await evaluate(client, `(() => {
    const globalName = ${JSON.stringify(fixture.bridge)};
    const bridge = window[globalName];
    const descriptor = Object.getOwnPropertyDescriptor(window, globalName);
    const before = bridge;
    let assignmentRejected = false;
    try { window[globalName] = null; } catch { assignmentRejected = true; }
    const snapshot = bridge && bridge.inspect();
    return {
      title: document.title,
      text: document.body.innerText.trim(),
      hasBridge: Boolean(bridge),
      bridgeFrozen: Boolean(bridge && Object.isFrozen(bridge)),
      descriptor: descriptor && { configurable: descriptor.configurable, enumerable: descriptor.enumerable, writable: descriptor.writable },
      retainedAfterAssignment: window[globalName] === before,
      assignmentRejected,
      snapshot,
      snapshotFrozen: Boolean(snapshot && Object.isFrozen(snapshot)),
      presentationFrozen: Boolean(snapshot && Object.isFrozen(snapshot.presentation)),
    };
  })()`);
  client.close();

  const consoleFailures = client.events.filter((event) =>
    (event.method === 'Runtime.consoleAPICalled' && ['error', 'warn', 'assert'].includes(event.params.type))
    || (event.method === 'Log.entryAdded' && ['error', 'warning'].includes(event.params.entry.level)),
  );
  if (consoleFailures.length) throw new Error(`Fixture emitted console failures: ${JSON.stringify(consoleFailures)}`);
  if (observed.title !== fixture.title || !observed.text.includes(fixture.rendered)) {
    throw new Error(`Fixture page identity or render failed: ${JSON.stringify({ title: observed.title, text: observed.text })}`);
  }
  if (!observed.hasBridge || !observed.bridgeFrozen || !observed.snapshotFrozen || !observed.presentationFrozen
    || !isDeepStrictEqual(observed.descriptor, { configurable: false, enumerable: false, writable: false })
    || !observed.retainedAfterAssignment) {
    throw new Error(`Fixture bridge mutability contract failed: ${JSON.stringify(observed)}`);
  }
  if (!isDeepStrictEqual(observed.snapshot, fixture.snapshot)) {
    throw new Error(`Fixture bridge snapshot drifted: ${JSON.stringify({ expected: fixture.snapshot, observed: observed.snapshot })}`);
  }
  console.log(`${fixtureName} local browser smoke passed`);
}

try {
  await main();
} finally {
  await stop(vite);
  await stop(chrome);
  if (profile) rmSync(profile, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
  rmSync(join(fixtureRoot, 'node_modules'), { recursive: true, force: true });
  rmSync(join(fixtureRoot, 'dist'), { recursive: true, force: true });
}
