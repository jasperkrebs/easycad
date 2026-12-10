// The EasyCAD connector (web/connector/): its MCP answers, its tools' schemas, where it finds a
// browser, its paths, and the desktop extension kept up to date. (The whole loop, a browser
// opening the app and rendering, is the connector check in scripts/connector-check.cjs.)

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { CONNECTOR_VERSION, INSTRUCTIONS, TOOLS, browserArgs, findBrowser, handle, resolvePath, slug } from '../web/connector/easycad-mcp.mjs';
import { packed } from './build-connector.mjs';

test('initialize names the server and hands over its instructions', async () => {
  const r = await handle({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-03-26' } });
  assert.equal(r.result.protocolVersion, '2025-03-26');
  assert.equal(r.result.serverInfo.name, 'easycad');
  assert.equal(r.result.serverInfo.version, CONNECTOR_VERSION);
  assert.deepEqual(r.result.capabilities, { tools: {} });
  assert.equal(r.result.instructions, INSTRUCTIONS);
});

test('tools/list: every tool named, described, with an object schema; names unique', async () => {
  const r = await handle({ jsonrpc: '2.0', id: 2, method: 'tools/list' });
  const names = r.result.tools.map((t) => t.name);
  assert.equal(new Set(names).size, names.length);
  for (const t of r.result.tools) {
    assert.match(t.name, /^[a-z_]{3,40}$/);
    assert.ok(t.description.length > 20, t.name);
    assert.equal(t.inputSchema.type, 'object', t.name);
    for (const req of t.inputSchema.required || []) assert.ok(req in t.inputSchema.properties, `${t.name}: ${req}`);
  }
  for (const n of ['open_project', 'save_project', 'set_settings', 'render', 'render_status', 'sheet', 'export_files', 'look']) assert.ok(names.includes(n), n);
});

test('notifications get no answer; unknown methods and tools are errors, not crashes', async () => {
  assert.equal(await handle({ jsonrpc: '2.0', method: 'notifications/initialized' }), null);
  assert.equal((await handle({ jsonrpc: '2.0', id: 3, method: 'nope' })).error.code, -32601);
  assert.equal((await handle({ jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'nope' } })).error.code, -32602);
  // A tool that throws answers with its message, marked as an error.
  const tools = [{ name: 'boom', description: 'x', inputSchema: { type: 'object' }, run: async () => { throw new Error('no file'); } }];
  const r = await handle({ jsonrpc: '2.0', id: 5, method: 'tools/call', params: { name: 'boom', arguments: {} } }, tools);
  assert.equal(r.result.isError, true);
  assert.equal(r.result.content[0].text, 'no file');
});

test('a browser is found where Chrome and Edge install on Windows, or as EASYCAD_BROWSER says', () => {
  const env = { PROGRAMFILES: 'C:\\Program Files', 'PROGRAMFILES(X86)': 'C:\\Program Files (x86)', LOCALAPPDATA: 'C:\\Users\\me\\AppData\\Local' };
  const edge = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
  assert.equal(findBrowser(env, 'win32', (p) => p === edge), edge);
  const chrome = 'C:\\Users\\me\\AppData\\Local\\Google\\Chrome\\Application\\chrome.exe';
  assert.equal(findBrowser(env, 'win32', (p) => p === chrome || p === edge), chrome);
  assert.equal(findBrowser({ EASYCAD_BROWSER: '/x/chrome' }, 'linux', () => false), '/x/chrome');
  assert.equal(findBrowser({}, 'darwin', () => false), null);
});

test('the browser runs headless and is never slowed down out of sight', () => {
  const args = browserArgs({});
  for (const a of ['--headless=new', '--remote-debugging-pipe', '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows']) assert.ok(args.includes(a), a);
  assert.ok(!browserArgs({ EASYCAD_SHOW: '1' }).includes('--headless=new'));
});

test('paths: absolute kept, ~ is home, relative in the project folder', () => {
  const base = path.resolve('/projects/mosso');
  assert.equal(resolvePath('render.png', base), path.join(base, 'render.png'));
  assert.equal(resolvePath(path.resolve('/elsewhere/a.png'), base), path.resolve('/elsewhere/a.png'));
  assert.equal(resolvePath('~/x.png', base), path.join(os.homedir(), 'x.png'));
  assert.throws(() => resolvePath('', base));
  assert.equal(slug('Mosso Lamp 300!'), 'mosso-lamp-300');
  assert.equal(slug(''), 'project');
});

test('the desktop extension is up to date with its manifest and launcher', () => {
  const kept = readFileSync(new URL('../web/connector/easycad.mcpb', import.meta.url));
  assert.ok(Buffer.compare(Buffer.from(packed()), kept) === 0, 'run node scripts/build-connector.mjs');
  const manifest = JSON.parse(readFileSync(new URL('../web/connector/manifest.json', import.meta.url), 'utf8'));
  assert.equal(manifest.server.entry_point, 'server/launcher.mjs');
  assert.equal(manifest.version, CONNECTOR_VERSION);
});

test('the launcher only takes the connector itself (not an error page)', () => {
  const launcher = readFileSync(new URL('../web/connector/launcher.mjs', import.meta.url), 'utf8');
  const connector = readFileSync(new URL('../web/connector/easycad-mcp.mjs', import.meta.url), 'utf8');
  const marker = launcher.match(/startsWith\('([^']+)'\)/)?.[1];
  assert.ok(marker && connector.startsWith(marker));
});

test('every tool the connector offers exists as a command in the app (or is the connector’s own)', () => {
  const api = readFileSync(new URL('../web/js/api.js', import.meta.url), 'utf8');
  const src = readFileSync(new URL('../web/connector/easycad-mcp.mjs', import.meta.url), 'utf8');
  const called = new Set([...src.matchAll(/call\('([a-zA-Z]+)'/g), ...src.matchAll(/window\.easycad\.([a-zA-Z]+)\(/g)].map((m) => m[1]));
  for (const name of called) assert.match(api, new RegExp(`\\b${name}(:| ?\\()`), `api.js has no ${name}`);
  assert.ok(TOOLS.length >= 15);
});
