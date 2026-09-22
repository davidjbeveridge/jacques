#!/usr/bin/env node
/** Bounded local Solid/Vite SSR + hydration proof; no host-generalization claim. */
import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { verifyViteKeyboardAccessibility } from './validate-vite-keyboard-accessibility.mjs';

const root = resolve(import.meta.dirname, '..');
const fixtureRoot = join(root, 'fixtures/solid-css-modules');
const runtimeRunId = process.env.JACQUES_PHASE_4A_RUNTIME_RUN_ID;
if (runtimeRunId !== undefined && !/^[0-9a-f]{32}$/.test(runtimeRunId)) {
  throw new Error('JACQUES_PHASE_4A_RUNTIME_RUN_ID must be exactly 32 lowercase hexadecimal characters.');
}
function emitRuntimeResult() {
  if (runtimeRunId === undefined) return;
  process.stdout.write(`JACQUES_PHASE_4A_RUNTIME_RESULT ${JSON.stringify({ schemaVersion: 'jacques-phase-4a-runtime-result/v1', target: 'solid-vite', runId: runtimeRunId, outcome: 'passed' })}\n`);
}
if (!new Set(['darwin', 'linux']).has(process.platform)) {
  throw new Error('The Solid/Vite SSR fixture validator supports only macOS and Linux until Windows has equivalent process-tree cleanup and no-follow containment.');
}
let activeChild;
let server;
let chrome;
let runRoot;
let chromeStartError;
let receivedSignal;
// The CLI owns a Unix process group for supervised runs. Keep every child in
// that group so its timeout cleanup reaches npm, the fixture server, and Chromium.
const useDetachedChildProcessGroups = process.platform !== 'win32' && process.env.JACQUES_RUNTIME_SUPERVISED !== '1';
const abortController = new AbortController();
const abortSignal = abortController.signal;

const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const interruptionError = () => new Error(`SSR fixture validation interrupted by ${receivedSignal || 'an abort signal'}.`);
function throwIfInterrupted() {
  if (abortSignal.aborted) throw interruptionError();
}
function sleep(ms) {
  return new Promise((resolveSleep, rejectSleep) => {
    if (abortSignal.aborted) {
      rejectSleep(interruptionError());
      return;
    }
    const timer = setTimeout(done, ms);
    const onAbort = () => {
      clearTimeout(timer);
      done(interruptionError());
    };
    function done(error) {
      abortSignal.removeEventListener('abort', onAbort);
      error ? rejectSleep(error) : resolveSleep();
    }
    abortSignal.addEventListener('abort', onAbort, { once: true });
  });
}
async function deadline(promise, label, milliseconds = 5_000) {
  throwIfInterrupted();
  let timer;
  let onAbort;
  try {
    return await Promise.race([
      promise,
      new Promise((_, rejectTimeout) => {
        const fail = (error) => rejectTimeout(error);
        timer = setTimeout(() => fail(new Error(`Timed out waiting for ${label}.`)), milliseconds);
        onAbort = () => {
          clearTimeout(timer);
          fail(interruptionError());
        };
        abortSignal.addEventListener('abort', onAbort, { once: true });
        if (abortSignal.aborted) onAbort();
      }),
    ]);
  } finally {
    clearTimeout(timer);
    if (onAbort) abortSignal.removeEventListener('abort', onAbort);
  }
}
function executionCopy(source, name) {
  throwIfInterrupted();
  runRoot = mkdtempSync(join(tmpdir(), `jacques-${name}-`));
  const destination = join(runRoot, 'fixture');
  cpSync(source, destination, { recursive: true, filter: (path) => !['node_modules', 'dist'].includes(path.split('/').at(-1)) });
  return destination;
}
function processGroupAlive(pid) {
  try {
    process.kill(-pid, 0);
    return true;
  } catch (error) {
    if (error?.code === 'ESRCH') return false;
    throw error;
  }
}
function signalProcessGroup(pid, signal) {
  try {
    process.kill(-pid, signal);
    return true;
  } catch (error) {
    if (error?.code === 'ESRCH') return false;
    throw error;
  }
}
async function waitForProcessGroupExit(pid) {
  for (let attempt = 0; attempt < 20; attempt += 1) {
    if (!processGroupAlive(pid)) return true;
    await pause(50);
  }
  return !processGroupAlive(pid);
}
async function stop(child, label) {
  if (!child) return;
  if (useDetachedChildProcessGroups && child.pid) {
    if (!processGroupAlive(child.pid)) return;
    if (!signalProcessGroup(child.pid, 'SIGTERM')) return;
    if (await waitForProcessGroupExit(child.pid)) return;
    if (!signalProcessGroup(child.pid, 'SIGKILL')) return;
    if (await waitForProcessGroupExit(child.pid)) return;
    throw new Error(`${label} process group did not exit after SIGTERM and SIGKILL.`);
  }
  if (child.exitCode !== null) return;
  const exited = new Promise((done) => child.once('exit', done));
  child.kill('SIGTERM');
  if (await Promise.race([exited.then(() => true), pause(1_000).then(() => false)])) return;
  child.kill('SIGKILL');
  if (await Promise.race([exited.then(() => true), pause(1_000).then(() => false)])) return;
  throw new Error(`${label} did not exit after SIGTERM and SIGKILL.`);
}
async function runChild(command, args, options, label) {
  throwIfInterrupted();
  const child = spawn(command, args, options);
  activeChild = child;
  try {
    await new Promise((resolveChild, rejectChild) => {
      let settled = false;
      let terminating = false;
      let timer;
      const finish = (callback, value) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        abortSignal.removeEventListener('abort', onAbort);
        callback(value);
      };
      const terminate = async (reason) => {
        if (settled || terminating) return;
        terminating = true;
        try {
          await stop(child, label);
          finish(rejectChild, reason);
        } catch (cleanupError) {
          finish(rejectChild, new Error(`${reason.message} Cleanup failed: ${cleanupError.message}`));
        }
      };
      const onAbort = () => { void terminate(interruptionError()); };
      timer = setTimeout(() => { void terminate(new Error(`${label} timed out.`)); }, 90_000);
      abortSignal.addEventListener('abort', onAbort, { once: true });
      child.once('error', (error) => { void terminate(new Error(`${label} failed to start: ${error.message}`)); });
      child.once('close', (code, signal) => {
        if (terminating) return;
        code === 0 ? finish(resolveChild) : finish(rejectChild, new Error(`${label} failed (${signal || code}).`));
      });
      if (abortSignal.aborted) onAbort();
    });
  } finally {
    if (activeChild === child) activeChild = undefined;
  }
}
async function waitFor(url, label, milliseconds = 5_000) {
  const until = Date.now() + milliseconds;
  let last;
  while (Date.now() < until) {
    throwIfInterrupted();
    const remaining = Math.max(1, Math.min(1_000, until - Date.now()));
    try {
      const response = await deadline(fetch(url, { signal: AbortSignal.timeout(remaining) }), label, remaining + 250);
      if (response.ok) return response;
      last = new Error(`HTTP ${response.status}`);
    } catch (error) {
      if (abortSignal.aborted) throw error;
      last = error;
    }
    const wait = Math.min(50, until - Date.now());
    if (wait > 0) await sleep(wait);
  }
  throw new Error(`Timed out waiting for ${label}: ${last?.message || 'unknown failure'}`);
}
function browserExecutable() {
  throwIfInterrupted();
  if (process.env.JACQUES_CHROME_BIN && existsSync(process.env.JACQUES_CHROME_BIN)) return process.env.JACQUES_CHROME_BIN;
  const cache = join(homedir(), '.cache/puppeteer/chrome-headless-shell');
  const candidates = [];
  const collect = (directory) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) collect(path);
      if (entry.isFile() && (entry.name === 'chrome-headless-shell' || entry.name === 'chrome-headless-shell.exe')) candidates.push(path);
    }
  };
  if (existsSync(cache)) collect(cache);
  candidates.sort();
  if (candidates.length) return candidates.at(-1);
  throw new Error('No local Chromium executable found. Set JACQUES_CHROME_BIN to a Chromium-family executable.');
}
async function chromiumDebugPort(profile) {
  const endpointFile = join(profile, 'DevToolsActivePort');
  const until = Date.now() + 5_000;
  let last;
  while (Date.now() < until) {
    throwIfInterrupted();
    if (chromeStartError) throw new Error(`Chromium failed to start: ${chromeStartError.message}`);
    if (chrome?.exitCode !== null) throw new Error('Chromium exited before exposing its private debugging endpoint.');
    try {
      const [portText, browserPath] = readFileSync(endpointFile, 'utf8').trim().split(/\r?\n/);
      const port = Number(portText);
      if (!Number.isInteger(port) || port < 1 || port > 65_535 || !browserPath?.startsWith('/devtools/browser/')) throw new Error('Chromium wrote an invalid private debugging endpoint.');
      const remaining = Math.max(1, until - Date.now());
      const version = await waitFor(`http://127.0.0.1:${port}/json/version`, 'local Chromium CDP', remaining).then((response) => response.json());
      if (version.webSocketDebuggerUrl !== `ws://127.0.0.1:${port}${browserPath}`) throw new Error('Chromium debugging endpoint does not match its private profile.');
      return port;
    } catch (error) {
      if (abortSignal.aborted) throw error;
      last = error;
    }
    const wait = Math.min(50, until - Date.now());
    if (wait > 0) await sleep(wait);
  }
  throw new Error(`Timed out waiting for Chromium private debugging endpoint: ${last?.message || 'unknown failure'}`);
}
function cdp(url) {
  const maxEvents = 1_024; const maxMessageBytes = 1_048_576; const maxEventBytes = 1_048_576; const socket = new WebSocket(url); let nextId = 0; let overflow; let retainedEventBytes = 0; const pending = new Map(); const events = [];
  const rawByteLength = (data) => typeof data === 'string' ? Buffer.byteLength(data) : data instanceof ArrayBuffer ? data.byteLength : ArrayBuffer.isView(data) ? data.byteLength : Infinity;
  socket.addEventListener('message', ({ data }) => { const bytes = rawByteLength(data); if (bytes > maxMessageBytes) { overflow ||= new Error(`CDP message limit (${maxMessageBytes} bytes) exceeded.`); socket.close(); return; } const message = JSON.parse(data); if (message.id) { const pendingReply = pending.get(message.id); if (!pendingReply) return; pending.delete(message.id); message.error ? pendingReply.reject(new Error(message.error.message)) : pendingReply.resolve(message.result); } else if (events.length < maxEvents && retainedEventBytes + bytes <= maxEventBytes) { events.push(message); retainedEventBytes += bytes; } else { overflow ||= new Error(`CDP unsolicited-event retention limit (${maxEvents} events, ${maxEventBytes} bytes) exceeded.`); socket.close(); } });
  const opened = new Promise((resolveOpen, rejectOpen) => { socket.addEventListener('open', resolveOpen, { once: true }); socket.addEventListener('error', () => rejectOpen(new Error('CDP socket failed to open.')), { once: true }); });
  return { async ready() { await deadline(opened, 'CDP socket'); if (overflow) throw overflow; }, send(method, params = {}) { if (overflow) return Promise.reject(overflow); const id = ++nextId; return deadline(new Promise((resolveReply, rejectReply) => { pending.set(id, { resolve: resolveReply, reject: rejectReply }); try { socket.send(JSON.stringify({ id, method, params })); } catch (error) { pending.delete(id); rejectReply(error); } }), `CDP ${method}`); }, assertHealthy() { if (overflow) throw overflow; }, events, close() { socket.close(); } };
}
async function evaluate(client, expression) {
  const result = await client.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text || 'Page evaluation failed.');
  return result.result.value;
}
const interrupt = (signal) => {
  if (receivedSignal) return;
  receivedSignal = signal;
  abortController.abort();
};
const onSigint = () => interrupt('SIGINT');
const onSigterm = () => interrupt('SIGTERM');
process.once('SIGINT', onSigint);
process.once('SIGTERM', onSigterm);

let failure;
try {
  const executionRoot = executionCopy(fixtureRoot, 'solid-vite-ssr');
  await runChild('npm', ['ci', '--ignore-scripts'], { cwd: executionRoot, stdio: 'inherit', detached: useDetachedChildProcessGroups }, 'Solid fixture dependency install');
  const vite = join(executionRoot, 'node_modules/vite/bin/vite.js');
  await runChild(process.execPath, [vite, 'build', '--config', 'vite.ssr-client.config.ts', '--outDir', 'dist/client', '--manifest'], { cwd: executionRoot, stdio: 'inherit', detached: useDetachedChildProcessGroups }, 'Solid fixture client build');
  await runChild(process.execPath, [vite, 'build', '--config', 'vite.ssr-server.config.ts', '--ssr', 'src/entry-server.tsx', '--outDir', 'dist/server'], { cwd: executionRoot, stdio: 'inherit', detached: useDetachedChildProcessGroups }, 'Solid fixture server build');
  const maxServerOutputBytes = 65_536; let serverOutput = ''; let serverOutputBytes = 0; let serverOutputOverflow;
  const appendServerOutput = (value) => { if (serverOutputOverflow) return; const text = String(value); const bytes = Buffer.byteLength(text); if (bytes > maxServerOutputBytes - serverOutputBytes) { serverOutputOverflow = new Error(`SSR server diagnostic limit (${maxServerOutputBytes} bytes) exceeded.`); return; } serverOutput += text; serverOutputBytes += bytes; };
  server = spawn(process.execPath, ['server.mjs'], { cwd: executionRoot, detached: useDetachedChildProcessGroups, stdio: ['ignore', 'pipe', 'pipe'] });
  server.once('error', (error) => { appendServerOutput(`server start failure: ${error.message}`); });
  for (const stream of [server.stdout, server.stderr]) stream.on('data', appendServerOutput);
  let port;
  for (let attempt = 0; attempt < 100; attempt += 1) {
    if (serverOutputOverflow) throw serverOutputOverflow;
    const match = serverOutput.match(/JACQUES_SSR_READY (\d+)/);
    if (match) { port = Number(match[1]); break; }
    if (server.exitCode !== null) throw new Error(`SSR server exited before readiness: ${serverOutput}`);
    await sleep(50);
  }
  if (serverOutputOverflow) throw serverOutputOverflow;
  if (!port) throw new Error(`Timed out waiting for SSR server readiness: ${serverOutput}`);
  const source = await (await waitFor(`http://127.0.0.1:${port}/`, 'SSR fixture')).text();
  if (!source.includes('data-jacques-render="server"') || !source.includes('data-jacques-hydrated="false"') || !/Hydration counter:(?:\s|<!--[^>]*-->)*0/.test(source) || !source.includes('data-jacques-behavior-probe') || !source.includes('data-jacques-controlled-toggle') || !source.includes('aria-pressed="false"') || !source.includes('aria-label="Toggle controlled state"') || !/Controlled:(?:\s|<!--[^>]*-->)*off/.test(source) || !source.includes('data-jacques-controlled-status') || !source.includes('role="status"') || !source.includes('aria-live="polite"') || !source.includes('aria-atomic="true"') || !/Controlled state:(?:\s|<!--[^>]*-->)*off/.test(source) || !source.includes('data-jacques-uncontrolled-input') || !/(?:value|defaultvalue)="seed"/.test(source) || !source.includes('data-jacques-behavior-frame') || !source.includes('data-jacques-slot-content') || !source.includes('Shared slot content') || !source.includes('data-jacques-child-action') || !source.includes('data-jacques-event-count') || !/Child events:(?:\s|<!--[^>]*-->)*0/.test(source)) throw new Error(`Server response is not the expected pre-hydration Solid markup: ${source}`);
  for (const rejectedPath of ['/.vite/manifest.json', '/../../server.mjs', '/assets/', '/not-in-manifest.js']) {
    const rejected = await deadline(fetch(`http://127.0.0.1:${port}${rejectedPath}`, { signal: AbortSignal.timeout(1_000) }), `asset rejection ${rejectedPath}`, 1_250);
    if (rejected.status !== 404 || (await rejected.text()).length !== 0) throw new Error(`SSR server exposed a non-manifest asset at ${rejectedPath}.`);
  }
  const profile = join(runRoot, 'chromium-profile');
  chrome = spawn(browserExecutable(), ['--headless=new', '--no-first-run', '--no-default-browser-check', '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank'], { detached: useDetachedChildProcessGroups, stdio: 'ignore' });
  chrome.once('error', (error) => { chromeStartError = error; });
  const chromePort = await chromiumDebugPort(profile);
  const pages = await waitFor(`http://127.0.0.1:${chromePort}/json/list`, 'local Chromium CDP').then((responseJson) => responseJson.json());
  const page = pages.find((candidate) => candidate.type === 'page');
  if (!page?.webSocketDebuggerUrl) throw new Error('Local Chromium did not expose a page CDP target.');
  const client = cdp(page.webSocketDebuggerUrl); await client.ready(); await client.send('Runtime.enable'); await client.send('Log.enable'); await client.send('Page.enable'); await client.send('Accessibility.enable'); await client.send('Page.navigate', { url: `http://127.0.0.1:${port}/` });
  let hydrated = false;
  for (let attempt = 0; attempt < 100; attempt += 1) { hydrated = await evaluate(client, 'Boolean(window.__JACQUES_SOLID_VITE_SSR_HYDRATED__)'); if (hydrated) break; await sleep(50); }
  if (!hydrated) {
    client.assertHealthy();
    const hydrationFailures = client.events.filter((event) => event.method === 'Runtime.exceptionThrown' || (event.method === 'Runtime.consoleAPICalled' && ['error', 'warn', 'assert'].includes(event.params.type)) || (event.method === 'Log.entryAdded' && ['error', 'warning'].includes(event.params.entry.level)));
    client.close();
    throw new Error(`Solid client did not signal hydration completion: ${JSON.stringify(hydrationFailures)}`);
  }
  await verifyViteKeyboardAccessibility({ client, evaluate: (expression) => evaluate(client, expression), sleep, fixtureName: 'Solid/Vite SSR fixture' });
  const observed = await evaluate(client, `(() => { const hydrationButton = document.querySelector('button[data-jacques-hydrated]'); const toggle = document.querySelector('[data-jacques-controlled-toggle]'); const input = document.querySelector('[data-jacques-uncontrolled-input]'); const childAction = document.querySelector('[data-jacques-child-action]'); const frame = document.querySelector('[data-jacques-behavior-frame]'); const surface = document.querySelector('main'); const before = hydrationButton?.getAttribute('data-jacques-hydrated'); input.value = 'typed'; childAction?.click(); hydrationButton?.click(); return new Promise((resolve) => setTimeout(() => resolve({ title: document.title, render: surface?.getAttribute('data-jacques-render'), hydrated: before, text: hydrationButton?.textContent, toggleText: toggle?.textContent, togglePressed: toggle?.getAttribute('aria-pressed'), inputValue: input?.value, slotText: document.querySelector('[data-jacques-slot-content]')?.textContent, eventText: document.querySelector('[data-jacques-event-count]')?.textContent, frameClass: frame?.className, frameBorder: frame ? getComputedStyle(frame).borderTop : '', devBridge: Boolean(window.__JACQUES_SOLID_DEV_BRIDGE__), actionColor: getComputedStyle(document.documentElement).getPropertyValue('--jacques-color-action-primary').trim(), surfaceBackground: surface ? getComputedStyle(surface).backgroundColor : '' }), 0)); })()`);
  const failures = client.events.filter((event) => event.method === 'Runtime.exceptionThrown' || (event.method === 'Runtime.consoleAPICalled' && ['error', 'warn', 'assert'].includes(event.params.type)) || (event.method === 'Log.entryAdded' && ['error', 'warning'].includes(event.params.entry.level)));
  client.assertHealthy();
  client.close();
  if (failures.length) throw new Error(`SSR fixture emitted client failures: ${JSON.stringify(failures)}`);
  if (observed.title !== 'JACQUES Solid/Vite SSR fixture' || observed.render !== 'server' || observed.hydrated !== 'true' || observed.text !== 'Hydration counter: 1' || observed.toggleText !== 'Controlled: on' || observed.togglePressed !== 'true' || observed.inputValue !== 'typed' || observed.slotText !== 'Shared slot content' || observed.eventText !== 'Child events: 1' || typeof observed.frameClass !== 'string' || observed.frameClass === 'summary' || observed.frameBorder !== '2px solid rgb(14, 116, 144)' || observed.devBridge || observed.actionColor !== '#0e7490' || observed.surfaceBackground !== 'rgba(0, 0, 0, 0)') throw new Error(`SSR/hydration contract failed: ${JSON.stringify(observed)}`);
  console.log('solid-vite SSR/hydration local browser fixture passed');
} catch (error) {
  failure = error;
}

let cleanupError;
for (const cleanup of [
  () => stop(activeChild, 'active fixture command'),
  () => stop(chrome, 'Chromium'),
  () => stop(server, 'SSR server'),
  () => { if (runRoot) rmSync(runRoot, { recursive: true, force: true }); },
]) {
  try {
    await cleanup();
  } catch (error) {
    cleanupError ??= error;
  }
}
process.removeListener('SIGINT', onSigint);
process.removeListener('SIGTERM', onSigterm);
if (cleanupError) throw cleanupError;
if (receivedSignal) {
  process.exitCode = receivedSignal === 'SIGINT' ? 130 : 143;
} else if (failure) {
  throw failure;
} else {
  emitRuntimeResult();
}
