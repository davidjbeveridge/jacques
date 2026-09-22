#!/usr/bin/env node
/**
 * One bounded local HTML -> screenshot evidence fixture.
 *
 * It is intentionally not a general HTML renderer, browser adapter, screenshot
 * comparison tool, or HTML security sanitizer. It validates one checked-in
 * source descriptor, serves an in-memory copy through loopback only, records
 * one fixed-viewport Chromium capture in a temporary workspace, and validates
 * that temporary PNG through the existing screenshot-intake route.
 */
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  existsSync,
  lstatSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  mkdirSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const scriptPath = fileURLToPath(import.meta.url);
const repositoryRoot = resolve(dirname(scriptPath), '..');
const canonicalFixtureRoot = join(repositoryRoot, 'fixtures', 'html-screenshot-evidence');
const htmlDescriptorPath = 'design/html/local-capture.html.yaml';
const htmlEvidencePath = 'design/html/local-capture.evidence.json';
const expectedHtmlPath = 'artifacts/local-capture.html';
const expectedServerPath = '/fixture.html';
const expectedViewport = { width: 960, height: 640, deviceScaleFactor: 1 };
const maxContractBytes = 64 * 1024;
const maxHtmlBytes = 2 * 1024 * 1024;
const maxCommandOutputBytes = 256 * 1024;
const maxScreenshotBytes = 4 * 1024 * 1024;
const maxCdpMessageBytes = 1_048_576;
const maxCdpEventBytes = 1_048_576;
const maxCdpEvents = 512;
const timeoutMs = 5_000;

function fail(message) {
  throw new Error(message);
}

function assertion(condition, message) {
  if (!condition) fail(message);
}

function sleep(milliseconds) {
  return new Promise((resolveSleep) => setTimeout(resolveSleep, milliseconds));
}

async function deadline(promise, label, milliseconds = timeoutMs) {
  let timer;
  try {
    return await Promise.race([
      promise,
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error(`Timed out waiting for ${label}.`)), milliseconds);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

function digest(bytes) {
  return `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
}

function plainObject(value, label) {
  assertion(value !== null && typeof value === 'object' && !Array.isArray(value), `${label} must be an object.`);
  return value;
}

function exactKeys(value, keys, label) {
  plainObject(value, label);
  const actual = Object.keys(value).sort();
  const expected = [...keys].sort();
  assertion(isDeepStrictEqual(actual, expected), `${label} has unsupported or missing keys.`);
}

function nonemptyString(value, label, maximum = 160) {
  assertion(typeof value === 'string' && value.length > 0 && value.length <= maximum && !value.includes('\0'), `${label} must be a bounded nonempty string.`);
  return value;
}

function positiveInteger(value, label, maximum = 100_000) {
  assertion(Number.isInteger(value) && value > 0 && value <= maximum, `${label} must be a bounded positive integer.`);
  return value;
}

function validateDigest(value, label) {
  nonemptyString(value, label, 71);
  assertion(/^sha256:[0-9a-f]{64}$/.test(value), `${label} must be a lowercase SHA-256 digest.`);
  return value;
}

function validateStructure(value) {
  exactKeys(value, ['hasDoctype', 'elements', 'warnings'], 'source.structure');
  assertion(value.hasDoctype === true, 'source.structure.hasDoctype must be true.');
  plainObject(value.elements, 'source.structure.elements');
  const expectedElements = ['body', 'button', 'head', 'html', 'main', 'section', 'style'];
  assertion(isDeepStrictEqual(Object.keys(value.elements).sort(), expectedElements), 'source.structure.elements must declare the fixed fixture element set.');
  for (const [name, count] of Object.entries(value.elements)) positiveInteger(count, `source.structure.elements.${name}`, 32);
  assertion(Array.isArray(value.warnings) && value.warnings.length === 0, 'source.structure.warnings must be empty for this static fixture.');
  return value;
}

function validateDom(value) {
  exactKeys(value, ['title', 'mainCount', 'headingText', 'buttonText', 'statusText'], 'dom');
  nonemptyString(value.title, 'dom.title');
  positiveInteger(value.mainCount, 'dom.mainCount', 8);
  nonemptyString(value.headingText, 'dom.headingText');
  nonemptyString(value.buttonText, 'dom.buttonText');
  nonemptyString(value.statusText, 'dom.statusText');
  return value;
}

function validateAccessibility(value) {
  exactKeys(value, ['heading', 'button', 'status'], 'accessibility');
  exactKeys(value.heading, ['role', 'name', 'level'], 'accessibility.heading');
  exactKeys(value.button, ['role', 'name'], 'accessibility.button');
  exactKeys(value.status, ['role', 'live', 'atomic'], 'accessibility.status');
  nonemptyString(value.heading.role, 'accessibility.heading.role', 32);
  nonemptyString(value.heading.name, 'accessibility.heading.name');
  nonemptyString(value.button.role, 'accessibility.button.role', 32);
  nonemptyString(value.button.name, 'accessibility.button.name');
  nonemptyString(value.status.role, 'accessibility.status.role', 32);
  positiveInteger(value.heading.level, 'accessibility.heading.level', 6);
  nonemptyString(value.status.live, 'accessibility.status.live', 32);
  assertion(typeof value.status.atomic === 'boolean', 'accessibility.status.atomic must be a boolean.');
  return value;
}

function loadContract(fixtureRoot) {
  const contractPath = join(fixtureRoot, htmlEvidencePath);
  const bytes = readFileSync(contractPath);
  assertion(bytes.length <= maxContractBytes, 'HTML screenshot evidence contract exceeds its fixed size limit.');
  let value;
  try {
    value = JSON.parse(bytes.toString('utf8'));
  } catch {
    fail('HTML screenshot evidence contract must be UTF-8 JSON.');
  }
  exactKeys(value, ['schemaVersion', 'kind', 'source', 'server', 'viewport', 'dom', 'accessibility'], 'HTML screenshot evidence contract');
  assertion(value.schemaVersion === 1, 'schemaVersion must be 1.');
  assertion(value.kind === 'jacques-html-screenshot-evidence', 'kind must be jacques-html-screenshot-evidence.');

  exactKeys(value.source, ['descriptor', 'path', 'digest', 'structure'], 'source');
  assertion(value.source.descriptor === htmlDescriptorPath, 'source.descriptor must name the fixed local HTML descriptor.');
  assertion(value.source.path === expectedHtmlPath, 'source.path must name the fixed local HTML file.');
  validateDigest(value.source.digest, 'source.digest');
  validateStructure(value.source.structure);

  exactKeys(value.server, ['path'], 'server');
  assertion(value.server.path === expectedServerPath, 'server.path must be the fixed loopback fixture route.');
  exactKeys(value.viewport, ['width', 'height', 'deviceScaleFactor'], 'viewport');
  assertion(isDeepStrictEqual(value.viewport, expectedViewport), 'viewport must be the fixed 960x640 scale-1 capture viewport.');

  validateDom(value.dom);
  validateAccessibility(value.accessibility);
  return value;
}

function runJacques(arguments_, label) {
  const result = spawnSync(
    'cargo',
    ['run', '--offline', '-q', '-p', 'jacques-cli', '--', ...arguments_],
    {
      cwd: repositoryRoot,
      encoding: 'utf8',
      env: { ...process.env, CARGO_NET_OFFLINE: 'true' },
      maxBuffer: maxCommandOutputBytes,
    },
  );
  if (result.error) fail(`${label} could not start.`);
  if (result.status !== 0) fail(`${label} rejected the declared local artifact.`);
  try {
    return JSON.parse(result.stdout);
  } catch {
    fail(`${label} did not return the expected JSON result.`);
  }
}

function validateInputSource(fixtureRoot, contract) {
  const validation = runJacques([
    'design', 'validate', 'html', '--workspace', fixtureRoot,
    '--descriptor', htmlDescriptorPath, '--json',
  ], 'HTML descriptor validation');
  assertion(validation?.operation === 'validate' && validation?.outcome === 'valid', 'HTML descriptor validation did not succeed.');

  const inspection = runJacques([
    'design', 'inspect', 'html', '--workspace', fixtureRoot,
    '--descriptor', htmlDescriptorPath, '--json',
  ], 'HTML descriptor inspection');
  const metadata = inspection?.metadata;
  assertion(inspection?.schemaVersion === 'jacques-html-inspection/v1' && metadata, 'HTML descriptor inspection has no valid metadata.');
  assertion(metadata.path === contract.source.path, 'HTML descriptor inspection returned an unexpected HTML path.');
  assertion(metadata.contentType === 'text/html', 'HTML descriptor inspection returned an unexpected content type.');
  assertion(metadata.digest === contract.source.digest, 'HTML descriptor inspection digest does not match the evidence contract.');
  assertion(isDeepStrictEqual(metadata.structure, contract.source.structure), 'HTML descriptor inspection structure does not match the evidence contract.');

  const sourcePath = join(fixtureRoot, expectedHtmlPath);
  assertion(lstatSync(sourcePath).isFile(), 'Static HTML fixture must remain a regular file after descriptor validation.');
  const source = readFileSync(sourcePath);
  assertion(source.length <= maxHtmlBytes, 'Static HTML fixture exceeds its fixed size limit.');
  assertion(digest(source) === contract.source.digest, 'In-memory HTML snapshot does not match its declared digest.');
  return source;
}

async function startFixtureServer(source, requestLog) {
  const server = createServer((request, response) => {
    const accepted = request.method === 'GET' && request.url === expectedServerPath;
    requestLog.push(accepted ? 'allowed' : 'rejected');
    if (!accepted) {
      response.writeHead(404, { 'Cache-Control': 'no-store', 'Content-Length': '0' });
      response.end();
      return;
    }
    response.writeHead(200, {
      'Cache-Control': 'no-store',
      'Content-Length': String(source.length),
      'Content-Security-Policy': "default-src 'none'; base-uri 'none'; connect-src 'none'; font-src 'none'; form-action 'none'; frame-src 'none'; img-src 'none'; media-src 'none'; object-src 'none'; script-src 'none'; style-src 'unsafe-inline'",
      'Content-Type': 'text/html; charset=utf-8',
      'Cross-Origin-Resource-Policy': 'same-origin',
      'X-Content-Type-Options': 'nosniff',
    });
    response.end(source);
  });
  await deadline(new Promise((resolveListen, rejectListen) => {
    server.once('error', rejectListen);
    server.listen(0, '127.0.0.1', resolveListen);
  }), 'loopback fixture server');
  const address = server.address();
  assertion(address && typeof address !== 'string' && Number.isInteger(address.port), 'Loopback fixture server did not bind a private port.');
  return { server, port: address.port };
}

function browserExecutable() {
  const override = process.env.JACQUES_CHROME_BIN;
  if (override && existsSync(override) && lstatSync(override).isFile()) return override;
  const cache = join(homedir(), '.cache', 'puppeteer', 'chrome-headless-shell');
  const candidates = [];
  const collect = (directory, depth = 0) => {
    if (depth > 8) return;
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) collect(path, depth + 1);
      if (entry.isFile() && (entry.name === 'chrome-headless-shell' || entry.name === 'chrome-headless-shell.exe')) candidates.push(path);
    }
  };
  if (existsSync(cache)) collect(cache);
  candidates.sort();
  if (candidates.length > 0) return candidates.at(-1);
  fail('No local Chromium executable found. Set JACQUES_CHROME_BIN to a local Chromium-family executable.');
}

async function chromiumDebugPort(chrome, profile, startError) {
  const endpointFile = join(profile, 'DevToolsActivePort');
  let lastError;
  for (let attempt = 0; attempt < 100; attempt += 1) {
    if (startError.value) fail('Chromium failed before exposing its private debugging endpoint.');
    if (chrome.exitCode !== null) fail('Chromium exited before exposing its private debugging endpoint.');
    try {
      const [portText, browserPath] = readFileSync(endpointFile, 'utf8').trim().split(/\r?\n/);
      const port = Number(portText);
      assertion(Number.isInteger(port) && port > 0 && port <= 65_535 && browserPath?.startsWith('/devtools/browser/'), 'Chromium wrote an invalid private debugging endpoint.');
      const response = await deadline(fetch(`http://127.0.0.1:${port}/json/version`), 'local Chromium CDP endpoint', 500);
      const version = await response.json();
      assertion(version.webSocketDebuggerUrl === `ws://127.0.0.1:${port}${browserPath}`, 'Chromium debugging endpoint did not match its private profile.');
      return port;
    } catch (error) {
      lastError = error;
      await sleep(50);
    }
  }
  fail(`Timed out waiting for local Chromium CDP${lastError ? '.' : '.'}`);
}

function rawByteLength(data) {
  if (typeof data === 'string') return Buffer.byteLength(data);
  if (data instanceof ArrayBuffer) return data.byteLength;
  if (ArrayBuffer.isView(data)) return data.byteLength;
  return Number.POSITIVE_INFINITY;
}

function cdp(url) {
  assertion(typeof WebSocket === 'function', 'This Node runtime does not provide WebSocket support required for local CDP.');
  const socket = new WebSocket(url);
  const pending = new Map();
  const handlers = new Map();
  const events = [];
  let nextId = 0;
  let retainedEventBytes = 0;
  let overflow;
  let handlerFailure;
  const opened = new Promise((resolveOpen, rejectOpen) => {
    socket.addEventListener('open', resolveOpen, { once: true });
    socket.addEventListener('error', () => rejectOpen(new Error('Local CDP socket failed to open.')), { once: true });
  });
  socket.addEventListener('message', ({ data }) => {
    const bytes = rawByteLength(data);
    if (bytes > maxCdpMessageBytes) {
      overflow ??= new Error('CDP message limit exceeded.');
      socket.close();
      return;
    }
    let message;
    try {
      message = JSON.parse(data);
    } catch {
      overflow ??= new Error('CDP returned invalid JSON.');
      socket.close();
      return;
    }
    if (message.id) {
      const waiter = pending.get(message.id);
      if (!waiter) return;
      pending.delete(message.id);
      message.error ? waiter.reject(new Error('Local CDP command failed.')) : waiter.resolve(message.result);
      return;
    }
    if (events.length >= maxCdpEvents || retainedEventBytes + bytes > maxCdpEventBytes) {
      overflow ??= new Error('CDP unsolicited-event retention limit exceeded.');
      socket.close();
      return;
    }
    events.push(message);
    retainedEventBytes += bytes;
    const handler = handlers.get(message.method);
    if (handler) {
      void Promise.resolve(handler(message.params)).catch(() => {
        handlerFailure ??= new Error('Local CDP event handler failed.');
      });
    }
  });
  return {
    async ready() {
      await deadline(opened, 'local CDP socket');
      this.assertHealthy();
    },
    on(method, handler) {
      assertion(!handlers.has(method), `CDP handler already registered for ${method}.`);
      handlers.set(method, handler);
    },
    send(method, params = {}) {
      this.assertHealthy();
      const id = ++nextId;
      return deadline(new Promise((resolveReply, rejectReply) => {
        pending.set(id, { resolve: resolveReply, reject: rejectReply });
        try {
          socket.send(JSON.stringify({ id, method, params }));
        } catch {
          pending.delete(id);
          rejectReply(new Error('Local CDP socket write failed.'));
        }
      }), `CDP ${method}`);
    },
    assertHealthy() {
      if (overflow) throw overflow;
      if (handlerFailure) throw handlerFailure;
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
  if (result.exceptionDetails) fail('Local browser evaluation failed.');
  return result.result.value;
}

function propertyValue(node, name) {
  return node.properties?.find((property) => property.name === name)?.value?.value;
}

async function accessibilityNode(client, selector) {
  const objectGroup = 'jacques-html-screenshot-evidence';
  const resolved = await client.send('Runtime.evaluate', {
    expression: `document.querySelector(${JSON.stringify(selector)})`,
    objectGroup,
    returnByValue: false,
  });
  try {
    assertion(!resolved.exceptionDetails && resolved.result?.objectId, 'Local browser could not resolve a declared accessibility target.');
    const result = await client.send('Accessibility.getPartialAXTree', {
      objectId: resolved.result.objectId,
      fetchRelatives: false,
    });
    const node = result.nodes?.[0];
    assertion(node, 'Local browser accessibility tree has no declared target.');
    return {
      role: node.role?.value,
      name: node.name?.value,
      level: propertyValue(node, 'level'),
      live: propertyValue(node, 'live'),
      atomic: propertyValue(node, 'atomic'),
    };
  } finally {
    await client.send('Runtime.releaseObjectGroup', { objectGroup });
  }
}

async function assertDomFacts(client, contract) {
  const observed = await evaluate(client, `(() => {
    const heading = document.querySelector('#fixture-title');
    const button = document.querySelector('#fixture-action');
    const status = document.querySelector('#fixture-status');
    return {
      title: document.title,
      mainCount: document.querySelectorAll('main').length,
      headingText: heading?.textContent?.trim(),
      buttonText: button?.textContent?.trim(),
      statusText: status?.textContent?.trim(),
      buttonType: button instanceof HTMLButtonElement ? button.type : null,
      buttonDescribedBy: button?.getAttribute('aria-describedby'),
      statusRole: status?.getAttribute('role'),
      statusLive: status?.getAttribute('aria-live'),
      statusAtomic: status?.getAttribute('aria-atomic'),
    };
  })()`);
  const declared = {
    title: observed.title,
    mainCount: observed.mainCount,
    headingText: observed.headingText,
    buttonText: observed.buttonText,
    statusText: observed.statusText,
  };
  assertion(isDeepStrictEqual(declared, contract.dom), 'Declared DOM facts did not match the rendered fixture.');
  assertion(observed.buttonType === 'button' && observed.buttonDescribedBy === 'fixture-summary', 'Local fixture button structure changed.');
  assertion(observed.statusRole === 'status' && observed.statusLive === 'polite' && observed.statusAtomic === 'true', 'Local fixture live-status structure changed.');
}

async function assertAccessibilityFacts(client, contract) {
  const heading = await accessibilityNode(client, '#fixture-title');
  const button = await accessibilityNode(client, '#fixture-action');
  const status = await accessibilityNode(client, '#fixture-status');
  assertion(
    heading.role === contract.accessibility.heading.role
      && heading.name === contract.accessibility.heading.name
      && Number(heading.level) === contract.accessibility.heading.level,
    'Declared heading accessibility facts did not match the local browser tree.',
  );
  assertion(
    button.role === contract.accessibility.button.role && button.name === contract.accessibility.button.name,
    'Declared button accessibility facts did not match the local browser tree.',
  );
  assertion(
    status.role === contract.accessibility.status.role
      && status.live === contract.accessibility.status.live
      && String(status.atomic) === String(contract.accessibility.status.atomic),
    'Declared status accessibility facts did not match the local browser tree.',
  );
}

async function waitForDocumentComplete(client) {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    if (await evaluate(client, 'document.readyState') === 'complete') return;
    await sleep(50);
  }
  fail('Local browser did not finish rendering the static fixture.');
}

function pngDimensions(bytes) {
  assertion(bytes.subarray(0, 8).equals(Buffer.from('\x89PNG\r\n\x1a\n', 'binary')), 'Local browser capture is not PNG data.');
  assertion(bytes.length >= 24 && bytes.subarray(12, 16).equals(Buffer.from('IHDR')), 'Local browser capture lacks PNG dimensions.');
  const width = bytes.readUInt32BE(16);
  const height = bytes.readUInt32BE(20);
  assertion(width > 0 && height > 0, 'Local browser capture has invalid PNG dimensions.');
  return { width, height };
}

function temporaryScreenshotWorkspace(runRoot, screenshot, dimensions) {
  const workspace = join(runRoot, 'screenshot-intake');
  mkdirSync(join(workspace, 'artifacts'), { recursive: true });
  mkdirSync(join(workspace, 'design', 'screenshot'), { recursive: true });
  writeFileSync(join(workspace, 'jacques.yaml'), [
    'schemaVersion: "1.0"',
    'kind: jacques-manifest',
    'id: html-screenshot-evidence-output',
    'version: 0.1.0',
    'repository:',
    '  role: application-system',
    '  topology: embedded',
    'design:',
    '  entryPoints: []',
    'policy:',
    '  profile: jacques',
    '  releaseChannel: development',
    'surfaces: []',
    'generated: []',
    '',
  ].join('\n'));
  writeFileSync(join(workspace, 'artifacts', 'local-capture.png'), screenshot);
  writeFileSync(join(workspace, 'design', 'screenshot', 'local-capture.screenshot.yaml'), [
    'schemaVersion: 1',
    'kind: jacques-screenshot-intake',
    'screenshot:',
    '  path: artifacts/local-capture.png',
    '  format: png',
    `  digest: ${digest(screenshot)}`,
    `  width: ${dimensions.width}`,
    `  height: ${dimensions.height}`,
    '  provenance:',
    '    origin: local-tool',
    '',
  ].join('\n'));
  return workspace;
}

function validateTemporaryScreenshot(runRoot, screenshot, dimensions) {
  const workspace = temporaryScreenshotWorkspace(runRoot, screenshot, dimensions);
  const descriptor = 'design/screenshot/local-capture.screenshot.yaml';
  const validation = runJacques([
    'design', 'validate', 'screenshot', '--workspace', workspace,
    '--descriptor', descriptor, '--json',
  ], 'Temporary screenshot descriptor validation');
  assertion(validation?.operation === 'validate' && validation?.outcome === 'valid', 'Temporary screenshot descriptor validation did not succeed.');
  const inspection = runJacques([
    'design', 'inspect', 'screenshot', '--workspace', workspace,
    '--descriptor', descriptor, '--json',
  ], 'Temporary screenshot descriptor inspection');
  const metadata = inspection?.metadata;
  assertion(
    inspection?.schemaVersion === 'jacques-screenshot-inspection/v1'
      && metadata?.path === 'artifacts/local-capture.png'
      && metadata.format === 'png'
      && metadata.digest === digest(screenshot)
      && metadata.width === dimensions.width
      && metadata.height === dimensions.height
      && metadata.provenance?.origin === 'local-tool',
    'Temporary screenshot inspection did not match the captured PNG.',
  );
}

async function stop(child) {
  if (!child || child.exitCode !== null) return;
  child.kill('SIGTERM');
  await Promise.race([
    new Promise((resolveExit) => child.once('exit', resolveExit)),
    sleep(1_000),
  ]);
  if (child.exitCode === null) {
    child.kill('SIGKILL');
    await Promise.race([
      new Promise((resolveExit) => child.once('exit', resolveExit)),
      sleep(1_000),
    ]);
  }
}

async function closeServer(server) {
  if (!server?.listening) return;
  await new Promise((resolveClose) => server.close(resolveClose));
}

/**
 * Internal test seam. Direct invocation permits no paths or other input.
 */
export async function validateHtmlScreenshotEvidence({ fixtureRoot = canonicalFixtureRoot } = {}) {
  assertion(process.platform !== 'win32', 'This bounded source-intake fixture requires the Unix HTML/screenshot readers.');
  const contract = loadContract(fixtureRoot);
  const source = validateInputSource(fixtureRoot, contract);
  const runRoot = mkdtempSync(join(tmpdir(), 'jacques-html-screenshot-evidence-'));
  let server;
  let chrome;
  let client;
  try {
    const requestLog = [];
    const loopback = await startFixtureServer(source, requestLog);
    server = loopback.server;
    const fixtureUrl = `http://127.0.0.1:${loopback.port}${expectedServerPath}`;
    const profile = join(runRoot, 'chromium-profile');
    const chromeStartError = { value: undefined };
    chrome = spawn(browserExecutable(), [
      '--headless=new',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-background-networking',
      '--disable-component-update',
      '--disable-default-apps',
      '--disable-domain-reliability',
      '--disable-features=MediaRouter,OptimizationHints,Translate',
      '--disable-sync',
      '--force-color-profile=srgb',
      '--metrics-recording-only',
      '--no-pings',
      '--remote-debugging-address=127.0.0.1',
      '--remote-debugging-port=0',
      '--host-resolver-rules=MAP * 0.0.0.0,EXCLUDE 127.0.0.1,EXCLUDE localhost',
      `--user-data-dir=${profile}`,
      'about:blank',
    ], { stdio: 'ignore' });
    chrome.once('error', () => { chromeStartError.value = true; });
    const debugPort = await chromiumDebugPort(chrome, profile, chromeStartError);
    const pagesResponse = await deadline(fetch(`http://127.0.0.1:${debugPort}/json/list`), 'local Chromium page list');
    const pages = await pagesResponse.json();
    const page = Array.isArray(pages) && pages.find((candidate) => candidate.type === 'page');
    assertion(page?.webSocketDebuggerUrl, 'Local Chromium did not expose a page target.');
    client = cdp(page.webSocketDebuggerUrl);
    await client.ready();
    await client.send('Runtime.enable');
    await client.send('Log.enable');
    await client.send('Page.enable');
    await client.send('Accessibility.enable');
    await client.send('Emulation.setDeviceMetricsOverride', {
      width: contract.viewport.width,
      height: contract.viewport.height,
      deviceScaleFactor: contract.viewport.deviceScaleFactor,
      mobile: false,
      screenWidth: contract.viewport.width,
      screenHeight: contract.viewport.height,
    });
    await client.send('Emulation.setVisibleSize', { width: contract.viewport.width, height: contract.viewport.height });

    let allowedRequests = 0;
    let blockedRequests = 0;
    client.on('Fetch.requestPaused', async ({ requestId, request }) => {
      if (request?.url === fixtureUrl) {
        allowedRequests += 1;
        await client.send('Fetch.continueRequest', { requestId });
      } else {
        blockedRequests += 1;
        await client.send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' });
      }
    });
    await client.send('Fetch.enable', { patterns: [{ urlPattern: '*', requestStage: 'Request' }] });
    await client.send('Page.navigate', { url: fixtureUrl });
    await waitForDocumentComplete(client);
    await sleep(100);
    client.assertHealthy();
    assertion(allowedRequests === 1 && blockedRequests === 0, 'Fixture page attempted a non-loopback request or did not use the one declared loopback request.');
    assertion(isDeepStrictEqual(requestLog, ['allowed']), 'Loopback server observed an undeclared fixture request.');

    await assertDomFacts(client, contract);
    await assertAccessibilityFacts(client, contract);
    const firstCapture = await client.send('Page.captureScreenshot', {
      format: 'png',
      fromSurface: true,
      captureBeyondViewport: false,
      optimizeForSpeed: false,
    });
    const secondCapture = await client.send('Page.captureScreenshot', {
      format: 'png',
      fromSurface: true,
      captureBeyondViewport: false,
      optimizeForSpeed: false,
    });
    assertion(typeof firstCapture.data === 'string' && typeof secondCapture.data === 'string', 'Local Chromium did not return screenshot data.');
    const screenshot = Buffer.from(firstCapture.data, 'base64');
    const secondScreenshot = Buffer.from(secondCapture.data, 'base64');
    assertion(screenshot.length > 0 && screenshot.length <= maxScreenshotBytes, 'Local Chromium screenshot exceeds its fixed size limit.');
    assertion(screenshot.equals(secondScreenshot), 'Two immediate captures of the unchanged fixed fixture differed.');
    const dimensions = pngDimensions(screenshot);
    assertion(isDeepStrictEqual(dimensions, { width: contract.viewport.width, height: contract.viewport.height }), 'Local Chromium screenshot dimensions do not match the fixed viewport.');
    validateTemporaryScreenshot(runRoot, screenshot, dimensions);

    const consoleFailures = client.events.filter((event) =>
      event.method === 'Runtime.exceptionThrown'
      || (event.method === 'Runtime.consoleAPICalled' && ['error', 'warn', 'assert'].includes(event.params.type))
      || (event.method === 'Log.entryAdded' && ['error', 'warning'].includes(event.params.entry.level)),
    );
    client.assertHealthy();
    assertion(consoleFailures.length === 0, 'Local static fixture emitted browser console failures.');
    return {
      schemaVersion: 'jacques-html-screenshot-evidence/v1',
      source: { digest: contract.source.digest, descriptorValidated: true },
      viewport: contract.viewport,
      dom: contract.dom,
      accessibility: contract.accessibility,
      network: { loopbackRequests: allowedRequests, blockedRequests },
      screenshot: {
        format: 'png',
        digest: digest(screenshot),
        width: dimensions.width,
        height: dimensions.height,
        repeatDigestMatch: true,
        descriptorValidated: true,
      },
    };
  } finally {
    client?.close();
    await stop(chrome);
    await closeServer(server);
    rmSync(runRoot, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
  }
}

async function main() {
  assertion(process.argv.length === 2, 'usage: node scripts/validate-html-screenshot-evidence.mjs');
  const evidence = await validateHtmlScreenshotEvidence();
  process.stdout.write(`${JSON.stringify(evidence)}\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main();
