// The claude.ai connector's server (server.js) with the real engine (web/pkg: scripts/build-web.sh
// first) and a store in memory; the pictures (picture.js); the app's link reader.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import * as engine from '../web/pkg/easycad_wasm.js';
import { projectLink } from '../web/js/templates.js';
import { VIEWS, png, sheet } from './picture.js';
import { createServer, joinFile, packLink, projectName, splitFile } from './server.js';

const root = fileURLToPath(new URL('..', import.meta.url));
engine.initSync({ module: fs.readFileSync(`${root}web/pkg/easycad_wasm_bg.wasm`) });
const SITE = 'https://example.github.io/easycad/';

function setup({ share = false } = {}) {
  const m = new Map();
  const links = new Map();
  const store = {
    list: async () => [...m.keys()].map((name) => ({ name, updated: 0 })),
    get: async (n) => m.get(n) ?? null,
    put: async (n, t) => void m.set(n, t),
    remove: async (n) => void m.delete(n),
    ...(share ? { share: async (t) => (links.set('0'.repeat(32), t), '0'.repeat(32)) } : {}),
  };
  const server = createServer({ engine, store, site: SITE, origin: 'https://c.example.workers.dev', fetchText: async (u) => fs.readFileSync(`${root}web/${u.slice(SITE.length)}`, 'utf8') });
  let id = 0;
  const call = async (name, args = {}) => (await server.handle({ jsonrpc: '2.0', id: ++id, method: 'tools/call', params: { name, arguments: args } })).result;
  const textOf = (r) => r.content.filter((c) => c.type === 'text').map((c) => c.text).join('\n');
  return { m, links, server, call, textOf };
}

test('MCP: initialize, tools, notifications, unknown methods', async () => {
  const { server } = setup();
  const init = await server.handle({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18' } });
  assert.equal(init.result.serverInfo.name, 'easycad');
  assert.ok(init.result.capabilities.tools);
  assert.equal(await server.handle({ jsonrpc: '2.0', method: 'notifications/initialized' }), null);
  const list = (await server.handle({ jsonrpc: '2.0', id: 2, method: 'tools/list' })).result.tools;
  for (const t of list) assert.equal(t.inputSchema.type, 'object', t.name);
  assert.ok(list.some((t) => t.name === 'compare'));
  assert.equal((await server.handle({ jsonrpc: '2.0', id: 3, method: 'nope' })).error.code, -32601);
  assert.equal((await server.handle({ jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'nope' } })).error.code, -32602);
});

test('a project from a template: settings, colours, recipe, pictures', async () => {
  const { m, call, textOf } = setup();
  assert.match(textOf(await call('new_project', { project: 'shade', template: 'lamp' })), /Made "shade"/);
  assert.match(textOf(await call('list_settings', { project: 'shade', filter: 'opening' })), /main\.opening = /);
  const set = await call('set_settings', { project: 'shade', values: { 'main.opening': 150, 'nope.x': 2 } });
  assert.ok(!set.isError, textOf(set));
  assert.match(textOf(set), /`nope\.x` is not a setting/);
  const settings = textOf(await call('list_settings', { project: 'shade', filter: 'main.opening' }));
  assert.match(settings, /main\.opening = 150 /);
  assert.ok((await call('set_colors', { project: 'shade', parts: { nope: '#ff0000' } })).isError);
  assert.ok(!(await call('set_colors', { project: 'shade', parts: { main: { color: '#7c3c3c', opacity: 0.5 } } })).isError);
  assert.equal(splitFile(m.get('shade')).colors.parts.main.color, '#7c3c3c');
  assert.equal(splitFile(m.get('shade')).colors.custom, true);
  // The recipe: exact-text edits, all or none.
  const recipe = textOf(await call('read_recipe', { project: 'shade' }));
  assert.match(recipe, /^\s*1\| easycad/);
  assert.ok((await call('edit_recipe', { project: 'shade', edits: [{ old: 'no such text', new: 'x' }] })).isError);
  const look = await call('look', { project: 'shade' });
  assert.equal(look.content[0].type, 'image');
  assert.equal(Buffer.from(look.content[0].data, 'base64').subarray(1, 4).toString(), 'PNG');
  const one = await call('look', { project: 'shade', azimuth: 0, elevation: -20 });
  assert.equal(one.content[0].type, 'image');
});

test('variants: copy, compare (settings not kept), compare projects, delete', async () => {
  const { m, call, textOf } = setup();
  await call('new_project', { project: 'a', template: 'lamp' });
  await call('copy_project', { from: 'a', to: 'b' });
  const before = m.get('a');
  const c = await call('compare', { project: 'a', view: 'cut', variants: [{ label: 'small', values: { 'main.opening': 120 } }, { label: 'wide', values: { 'main.opening': 300 }, colors: { main: '#7c3c3c' } }] });
  assert.equal(c.content[0].type, 'image');
  assert.equal(m.get('a'), before, 'variants are not kept');
  assert.equal((await call('compare', { projects: ['a', 'b'] })).content[0].type, 'image');
  assert.ok((await call('compare', { projects: ['a', 'missing'] })).isError);
  assert.match(textOf(await call('delete_project', { project: 'b' })), /Deleted/);
  assert.deepEqual([...m.keys()], ['a']);
});

test('import refuses what isn’t a project; names are checked', async () => {
  const { call } = setup();
  assert.ok((await call('import_project', { project: 'x', text: 'hello' })).isError);
  assert.ok((await call('read_recipe', { project: '../etc' })).isError);
  assert.equal(projectName('Mosso lamp 300.easycad'), 'Mosso lamp 300');
  assert.throws(() => projectName(''));
});

test('a broken recipe is kept, with its errors', async () => {
  const { call, textOf } = setup();
  await call('new_project', { project: 'a', template: 'lamp' });
  const r = await call('write_recipe', { project: 'a', recipe: 'easycad 0.1\nnope = nothing(\n' });
  assert.ok(r.isError);
  assert.match(textOf(r), /error/);
  assert.match(textOf(await call('read_recipe', { project: 'a' })), /nope = nothing/);
});

test('Open in EasyCAD: an inline link the app reads back, or a short one', async () => {
  const { call, textOf } = setup();
  await call('new_project', { project: 'mosso 300', template: 'lamp' });
  await call('set_colors', { project: 'mosso 300', parts: { main: '#7c3c3c' } });
  const text = textOf(await call('open_in_app', { project: 'mosso 300' }));
  const link = new URL(text.match(/https:\S+/)[0]);
  assert.equal(link.origin + link.pathname, SITE);
  const got = projectLink(link.hash);
  assert.equal(got.name, 'mosso 300');
  const file = await new Response(new Blob([got.open]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).text();
  assert.match(file, /easycad 0\.1/);
  assert.equal(splitFile(file).colors.parts.main.color, '#7c3c3c');

  const short = setup({ share: true });
  await short.call('new_project', { project: 'p', template: 'lamp' });
  const s = projectLink(new URL(short.textOf(await short.call('open_in_app', { project: 'p' })).match(/https:\S+/)[0]).hash);
  assert.equal(s.load, `https://c.example.workers.dev/f/${'0'.repeat(32)}`);
  assert.match(short.links.get('0'.repeat(32)), /easycad 0\.1/);
});

test('the app reads only its own links', async () => {
  assert.equal(projectLink(''), null);
  assert.equal(projectLink('#settings'), null);
  assert.equal(projectLink('#load=http://x.example/f/' + '0'.repeat(32)), null, 'not https');
  assert.equal(projectLink('#load=https://x.example/other'), null);
  assert.equal(projectLink('#open=not%20base64!'), null);
  const p = projectLink(`#open=${await packLink('easycad 0.1')}&name=a`);
  assert.equal(p.name, 'a');
});

test('the file comes apart and back together', () => {
  const f = { recipe: 'easycad 0.1\n', colors: { parts: {} }, printer: { printer: 'p1p', settings: {} }, plan: null };
  const back = splitFile(joinFile(f, SITE));
  assert.deepEqual(back.colors, f.colors);
  assert.deepEqual(back.printer, f.printer);
  assert.equal(back.recipe.trim(), 'easycad 0.1');
});

test('pictures: a sheet of views is a PNG', async () => {
  const shape = { positions: new Float32Array([0, 0, 0, 10, 0, 0, 0, 0, 10]), indices: new Uint32Array([0, 1, 2]), partRuns: [], colors: [] };
  const s = sheet(Object.keys(VIEWS).map((v) => ({ shape, view: VIEWS[v], label: v })), { cell: 80 });
  const bytes = await png(s.img, s.w, s.h);
  assert.equal(Buffer.from(bytes).subarray(1, 4).toString(), 'PNG');
});

test('something new: a recipe written from the reference, its G-code from EasyCAD, the printer', async () => {
  const { m, call, textOf } = setup();
  const files = new Map();
  const ref = textOf(await call('language_reference'));
  assert.match(ref, /vase_spiral/);
  const recipe = `easycad 0.1
project "Test cylinder"
printer "Ginger G1"
param radius = 50 mm in 10..300 "Radius"
param turns = 10 in 1..200 step 1 "Turns"
param layer = 2 mm in 0.5..4 "Layer height"
param line = 5 mm in 2..12 "Line width"
base = circle(radius)
wall = loft([base, base |> move(z: turns * layer)])
print vase_spiral(wall, layer: layer, width: line, flow: 100)
`;
  const made = await call('new_project', { project: 'cylinder', recipe });
  assert.ok(!made.isError, textOf(made));
  assert.match(textOf(made), /10 layers, 20 mm tall/);
  assert.ok((await call('new_project', { project: 'cylinder', recipe })).isError, 'no overwriting');
  assert.ok((await call('new_project', { project: 'x', recipe: 'print nothing' })).isError);
  assert.match(textOf(await call('export_gcode', { project: 'cylinder' })), /^print: cylinder\.gcode/);
  // No download store here: the G-code's first lines.
  const g = await call('export_gcode', { project: 'cylinder', which: 'print', lines: 400 });
  assert.match(textOf(g), /Ginger G1/);
  assert.match(textOf(g), /_GINGER_EXTRUDER_SET_UP/);
  assert.ok((await call('export_gcode', { project: 'cylinder', which: 'print:5' })).isError);
  // The printer: settings kept in the file, a switch rewrites the recipe's printer line.
  await call('set_printer', { project: 'cylinder', settings: { travelSpeed: 50 } });
  assert.equal(splitFile(m.get('cylinder')).printer.settings.travelSpeed, 50);
  await call('set_printer', { project: 'cylinder', printer: 'p1p' });
  assert.match(splitFile(m.get('cylinder')).recipe, /printer "Bambu P1P/);
  assert.match(textOf(await call('export_gcode', { project: 'cylinder', which: 'print', lines: 400 })), /P1P|Bambu/);
  assert.equal(files.size, 0);
});

test('export_gcode keeps the file for a download link when the store can', async () => {
  const m = new Map();
  const kept = [];
  const store = { list: async () => [], get: async (n) => m.get(n) ?? null, put: async (n, t) => void m.set(n, t), remove: async () => {}, keepFile: async (name, data) => (kept.push({ name, data }), 'c'.repeat(32)) };
  const server = createServer({ engine, store, site: SITE, origin: 'https://c.example.workers.dev', fetchText: async (u) => fs.readFileSync(`${root}web/${u.slice(SITE.length)}`, 'utf8') });
  const call = async (name, args) => (await server.handle({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } })).result;
  await call('new_project', { project: 'vessel', template: 'vessel' });
  const r = await call('export_gcode', { project: 'vessel', which: 'print' });
  assert.match(r.content[0].text, /Download \(30 days\): https:\/\/c\.example\.workers\.dev\/d\/c{32}\/vessel\.gcode/);
  assert.equal(kept.length, 1);
  assert.ok(new TextDecoder().decode(kept[0].data).includes('G1 '));
});

test('a scaled print: kept in the file, its G-code scaled for the chosen printer', async () => {
  const { m, call, textOf } = setup();
  const recipe = 'easycad 0.1\nprinter "Ginger G1"\nbase = circle(50)\nwall = loft([base, base |> move(z: 20)])\nprint vase_spiral(wall, layer: 2, width: 5, flow: 100)\n';
  await call('new_project', { project: 'big', recipe });
  assert.match(textOf(await call('set_printer', { project: 'big', printer: 'p1p', scale: 10 })), /scaled 1:10/);
  assert.equal(splitFile(m.get('big')).printer.scale, 0.1);
  const g = textOf(await call('export_gcode', { project: 'big', which: 'print', lines: 12 }));
  assert.match(g, /; scaled 1:10 \(positions, line widths and layer heights\), flow at most 20 mm3\/s/);
  assert.match(g, /lineWidth=0\.5 layerHeight=0\.2 flow 20 mm3\/s/);
  await call('set_printer', { project: 'big', scale: 1 });
  assert.equal(splitFile(m.get('big')).printer.scale, undefined);
});
