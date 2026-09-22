import { closeSync, constants, fstatSync, openSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, posix, resolve, sep } from 'node:path';

if (!new Set(['darwin', 'linux']).has(process.platform)) {
  throw new Error('The Svelte/Vite SSR fixture server supports only macOS and Linux until Windows has equivalent no-follow containment.');
}

const { renderApp } = await import('./dist/server/entry-server.js');
const root = new URL('.', import.meta.url).pathname;
const clientRoot = join(root, 'dist/client');
const manifest = JSON.parse(readFileSync(join(clientRoot, '.vite/manifest.json'), 'utf8'));
const entry = manifest['ssr.html'];
if (!entry?.file) throw new Error('SSR client manifest is missing ssr.html. Run npm run build:ssr first.');

const contentTypes = { '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8' };
const isAssetPath = (value) => typeof value === 'string' && value.length > 0 && value === posix.normalize(value) && !value.startsWith('/') && !value.includes('\\') && !value.split('/').includes('..');
const assets = new Map();
const visited = new Set();
function captureAsset(pathname) {
  if (!isAssetPath(pathname) || !['.css', '.js'].includes(extname(pathname))) throw new Error('SSR client manifest references an unsupported asset.');
  if (assets.has(pathname)) return;
  const file = resolve(clientRoot, pathname);
  if (!file.startsWith(`${clientRoot}${sep}`)) throw new Error('SSR client manifest references an unsafe asset.');
  let descriptor;
  try {
    descriptor = openSync(file, constants.O_RDONLY | constants.O_NOFOLLOW);
    if (!fstatSync(descriptor).isFile()) throw new Error('SSR client manifest references an unsafe asset.');
    assets.set(pathname, { body: readFileSync(descriptor), type: contentTypes[extname(pathname)] });
  } finally { if (descriptor !== undefined) closeSync(descriptor); }
}
function captureManifestEntry(key) {
  if (visited.has(key)) return;
  visited.add(key);
  const item = manifest[key];
  if (!item || typeof item !== 'object') throw new Error('SSR client manifest has an invalid dependency.');
  captureAsset(item.file);
  for (const field of ['css', 'assets']) for (const asset of item[field] || []) captureAsset(asset);
  for (const field of ['imports', 'dynamicImports']) for (const dependency of item[field] || []) {
    if (typeof dependency !== 'string' || !Object.hasOwn(manifest, dependency)) throw new Error('SSR client manifest has an invalid dependency.');
    captureManifestEntry(dependency);
  }
}
captureManifestEntry('ssr.html');
const html = async () => { const rendered = await renderApp(); return `<!doctype html><html lang="en"><head><meta charset="UTF-8" /><meta name="viewport" content="width=device-width, initial-scale=1.0" /><title>JACQUES Svelte/Vite SSR fixture</title>${rendered.head}${(entry.css || []).map((asset) => `<link rel="stylesheet" href="/${asset}" />`).join('')}</head><body><div id="app">${rendered.body}</div><script type="module" src="/${entry.file}"></script></body></html>`; };

const server = createServer(async (request, response) => {
  if (request.url === '/' || request.url === '/index.html') {
    try {
      const responseHtml = await html();
      response.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
      response.end(responseHtml);
    } catch {
      response.writeHead(500).end();
    }
    return;
  }
  let pathname;
  try { pathname = new URL(request.url || '/', 'http://127.0.0.1').pathname; } catch { response.writeHead(404).end(); return; }
  if (!pathname.startsWith('/') || pathname.includes('..') || pathname.includes('\\') || pathname.endsWith('/')) {
    response.writeHead(404).end();
    return;
  }
  const asset = assets.get(pathname.slice(1));
  if (!asset) { response.writeHead(404).end(); return; }
  response.writeHead(200, { 'content-type': asset.type, 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' });
  response.end(asset.body);
});

server.listen(0, '127.0.0.1', () => {
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('SSR server did not bind a TCP address.');
  process.stdout.write(`JACQUES_SSR_READY ${address.port}\n`);
});
