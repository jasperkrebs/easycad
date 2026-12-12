// The connector on a computer of your own: its file store, its web addresses (routes.js, the
// same as on Cloudflare), the render queue (with a stand-in browser), feature requests, and
// its settings. The real browser render was run by hand (docs/mac-server.md).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import * as engine from '../web/pkg/easycad_wasm.js';
import { fileStore, settings } from './node.mjs';
import { createRenderer } from './renderer.mjs';
import { route, same } from './routes.js';
import { createServer } from './server.js';

const root = fileURLToPath(new URL('..', import.meta.url));
engine.initSync({ module: fs.readFileSync(`${root}web/pkg/easycad_wasm_bg.wasm`) });
const SITE = 'https://example.github.io/easycad/';
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'easycad-'));
const recipe = 'easycad 0.1\nprinter "Ginger G1"\nbase = circle(50)\nwall = loft([base, base |> move(z: 20)])\nprint vase_spiral(wall, layer: 2, width: 5, flow: 100)\n';

test('the file store: projects, links and downloads as files', async () => {
  const s = fileStore(tmp());
  await s.put('mosso 300', 'a');
  await s.put('Ünïcode/../x', 'b');
  assert.deepEqual((await s.list()).map((p) => p.name).sort(), ['mosso 300', 'Ünïcode/../x']);
  assert.equal(await s.get('Ünïcode/../x'), 'b');
  await s.remove('mosso 300');
  assert.equal(await s.get('mosso 300'), null);
  const id = await s.share('easycad 0.1');
  assert.equal(await s.link(id), 'easycad 0.1');
  assert.equal(await s.link('../../etc/passwd'), null);
  const f = await s.keepFile('../a.gcode', new Uint8Array([1, 2, 3]));
  const got = await s.file(f);
  assert.equal(got.name, 'a.gcode');
  assert.deepEqual([...got.data], [1, 2, 3]);
  assert.equal(await s.file('0'.repeat(32)), null);
});

test('the addresses: the password, links, downloads, MCP', async () => {
  const store = fileStore(tmp());
  const server = () => createServer({ engine, store, site: SITE, origin: 'https://mac.example.ts.net' });
  const go = (url, init) => route(new Request(`https://mac.example.ts.net${url}`, init), { password: 'right-password-1', store, server });
  assert.equal((await go('/')).status, 200);
  assert.equal((await go('/mcp/wrong', { method: 'POST', body: '{}' })).status, 401);
  assert.equal((await go('/mcp/%E0%A4%A', { method: 'POST', body: '{}' })).status, 401);
  assert.equal((await go('/mcp/right-password-1')).status, 405);
  assert.equal((await go('/mcp/right-password-1', { method: 'POST', body: 'not json' })).status, 400);
  assert.equal((await go('/mcp/right-password-1', { method: 'POST', body: '{"jsonrpc":"2.0","method":"notifications/initialized"}' })).status, 202);
  const call = async (name, args) => (await (await go('/mcp/right-password-1', { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }) })).json()).result;
  await call('new_project', { project: 'cyl', recipe });
  const g = (await call('export_gcode', { project: 'cyl', which: 'print' })).content[0].text;
  const link = g.match(/https:\/\/mac\.example\.ts\.net(\/d\/\S+)/)[1];
  const dl = await go(link);
  assert.equal(dl.status, 200);
  assert.match(dl.headers.get('content-disposition'), /attachment; filename="cyl\.gcode"/);
  assert.match(await dl.text(), /G1 /);
  const open = (await call('open_in_app', { project: 'cyl' })).content[0].text;
  const f = decodeURIComponent(open.match(/load=([^&]+)/)[1]).replace('https://mac.example.ts.net', '');
  const linked = await go(f);
  assert.equal(linked.headers.get('access-control-allow-origin'), '*');
  assert.match(await linked.text(), /easycad 0\.1/);
  assert.equal((await go('/d/' + '0'.repeat(32) + '/x')).status, 404);
  assert.ok(same('abc', 'abc') && !same('abc', 'abd') && !same('abc', 'abcd'));
});

test('renders: queued one at a time, pictures kept, progress, stop', async () => {
  const store = fileStore(tmp());
  const calls = [];
  let release;
  const gate = new Promise((r) => (release = r));
  const png = `data:image/png;base64,${Buffer.from('png').toString('base64')}`;
  const browser = {
    gpu: 'Test GPU',
    ready: async () => {},
    call: async (name, ...args) => {
      calls.push(name);
      if (name === 'renderSettings') return { final: { size: 2000, samples: 100 }, preview: { size: 600, samples: 16 } };
      if (name === 'save') return 'easycad 0.1\n';
      if (name === 'renderProgress') return { samples: 3, target: 10 };
      return { ok: true };
    },
    eval: async (expr) => {
      if (expr.includes('stopRender')) return null;
      await gate;
      return { state: 'done', samples: 10, width: 400, height: 300, seconds: 2, png, denoised: png, small: 'data:image/jpeg;base64,AAAA' };
    },
  };
  const renderer = createRenderer(store, { browser, log: () => {} });
  const server = createServer({ engine, store, site: SITE, origin: 'https://mac.example.ts.net', renderer });
  const call = async (name, args) => (await server.handle({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } })).result;
  await call('new_project', { project: 'lamp', recipe });
  const first = (await call('render', { project: 'lamp', quality: 'preview', samples: 10, wait_seconds: 0 })).content[0].text;
  assert.match(first, /under way: 3 \/ 10 samples/);
  const second = (await call('render', { project: 'lamp', wait_seconds: 0 })).content[0].text;
  assert.match(second, /number 1 in the queue/);
  const id = second.match(/Render (\w+)/)[1];
  assert.match((await call('stop_render', { id })).content[0].text, /Stopping/);
  release();
  const done = await call('render_status', { wait_seconds: 5, id: first.match(/Render (\w+)/)[1] });
  assert.match(done.content[0].text, /Rendered 10 samples, 400×300/);
  assert.match(done.content[0].text, /https:\/\/mac\.example\.ts\.net\/d\/[0-9a-f]{32}\/lamp-render-\d+-denoised\.png/);
  assert.equal(done.content[1].type, 'image');
  assert.equal(renderer.job(id).state, 'stopped');
  assert.deepEqual(calls.filter((c) => c === 'open').length, 1, 'the stopped job never ran');
  // Without a renderer (Cloudflare): no render tools.
  const plain = createServer({ engine, store, site: SITE });
  const names = (await plain.handle({ jsonrpc: '2.0', id: 1, method: 'tools/list' })).result.tools.map((t) => t.name);
  assert.ok(!names.includes('render'));
});

test('feature requests: only once agreed; through the proxy, or a prefilled page', async () => {
  const store = fileStore(tmp());
  const sent = [];
  const realFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    sent.push({ url: String(url), init });
    return new Response(JSON.stringify({ number: 7, url: 'https://github.com/o/r/issues/7' }), { status: 201 });
  };
  try {
    const input = { title: 'Text outlines', wanted: 'a name on a vase', missing: 'no text step', proposal: 'text(string, font, size) → curves' };
    const viaProxy = createServer({ engine, store, site: SITE, requests: { proxy: 'https://proxy.example', password: 'pw', repo: 'o/r' } });
    const call = async (s, args) => (await s.handle({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'request_feature', arguments: args } })).result;
    assert.ok((await call(viaProxy, { ...input, agreed: false })).isError);
    assert.equal(sent.length, 0);
    assert.match((await call(viaProxy, { ...input, agreed: true })).content[0].text, /Filed: https:\/\/github\.com\/o\/r\/issues\/7/);
    assert.equal(sent[0].url, 'https://proxy.example/feature-request');
    assert.equal(sent[0].init.headers.authorization, 'Bearer pw');
    assert.match(JSON.parse(sent[0].init.body).body, /claude\.ai connector/);
    const noProxy = createServer({ engine, store, site: SITE, requests: { repo: 'o/r' } });
    assert.match((await call(noProxy, { ...input, agreed: true })).content[0].text, /https:\/\/github\.com\/o\/r\/issues\/new\?/);
  } finally {
    globalThis.fetch = realFetch;
  }
});

test('settings: the file, then the environment', () => {
  const home = tmp();
  fs.mkdirSync(path.join(home, '.easycad'));
  fs.writeFileSync(path.join(home, '.easycad', 'server.json'), JSON.stringify({ password: 'from-file-123', port: 9000, publicUrl: 'https://mac.ts.net/' }));
  const c = settings({}, home);
  assert.equal(c.password, 'from-file-123');
  assert.equal(c.port, 9000);
  assert.equal(c.publicUrl, 'https://mac.ts.net');
  assert.equal(c.render, true);
  assert.equal(settings({ EASYCAD_PASSWORD: 'env', EASYCAD_RENDER: '0' }, home).password, 'env');
  assert.equal(settings({ EASYCAD_RENDER: '0' }, home).render, false);
});
