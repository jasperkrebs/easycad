// The claude.ai connector on Cloudflare Workers: the engine (WebAssembly), the projects in a
// Durable Object's SQLite, and the MCP endpoint at /mcp/<EASYCAD_PASSWORD>. server.js has the
// tools; docs/agents.md how to add it in claude.ai.

import { DurableObject } from 'cloudflare:workers';
import * as engine from '../web/pkg/easycad_wasm.js';
import wasm from '../web/pkg/easycad_wasm_bg.wasm';
import { createServer } from './server.js';

engine.initSync({ module: wasm });

const SITE = 'https://jasperkrebs.github.io/easycad/';

/** The projects: one Durable Object (one SQLite table), so every call sees the same files. */
export class Projects extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec('CREATE TABLE IF NOT EXISTS projects (name TEXT PRIMARY KEY, text TEXT NOT NULL, updated INTEGER NOT NULL)');
    this.sql.exec('CREATE TABLE IF NOT EXISTS links (id TEXT PRIMARY KEY, text TEXT NOT NULL, made INTEGER NOT NULL)');
    // Exported files (G-code) to download, in pieces under SQLite's 2 MB a value.
    this.sql.exec('CREATE TABLE IF NOT EXISTS files (id TEXT NOT NULL, piece INTEGER NOT NULL, name TEXT NOT NULL, data BLOB NOT NULL, made INTEGER NOT NULL, PRIMARY KEY (id, piece))');
  }
  /** Keeps an exported file for 30 days; its id. */
  keepFile(name, data) {
    const id = newId();
    const now = Date.now();
    this.sql.exec('DELETE FROM files WHERE made < ?', now - 30 * 864e5);
    const PIECE = 1 << 20;
    for (let i = 0, k = 0; i < Math.max(1, data.length); i += PIECE, k++) this.sql.exec('INSERT INTO files (id, piece, name, data, made) VALUES (?, ?, ?, ?, ?)', id, k, name, data.subarray(i, i + PIECE), now);
    return id;
  }
  file(id) {
    const rows = this.sql.exec('SELECT name, data FROM files WHERE id = ? ORDER BY piece', id).toArray();
    if (!rows.length) return null;
    const parts = rows.map((r) => new Uint8Array(r.data));
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of parts) (out.set(p, at), (at += p.length));
    return { name: String(rows[0].name), data: out };
  }
  /** A copy of a project for an "Open in EasyCAD" link; links older than 30 days go. */
  share(text) {
    const id = newId();
    this.sql.exec('DELETE FROM links WHERE made < ?', Date.now() - 30 * 864e5);
    this.sql.exec('INSERT INTO links (id, text, made) VALUES (?, ?, ?)', id, text, Date.now());
    return id;
  }
  link(id) {
    const rows = this.sql.exec('SELECT text FROM links WHERE id = ?', id).toArray();
    return rows.length ? String(rows[0].text) : null;
  }
  list() {
    return this.sql.exec('SELECT name, updated FROM projects ORDER BY updated DESC').toArray();
  }
  get(name) {
    const rows = this.sql.exec('SELECT text FROM projects WHERE name = ?', name).toArray();
    return rows.length ? String(rows[0].text) : null;
  }
  put(name, text) {
    this.sql.exec('INSERT INTO projects (name, text, updated) VALUES (?, ?, ?) ON CONFLICT(name) DO UPDATE SET text = excluded.text, updated = excluded.updated', name, text, Date.now());
  }
  remove(name) {
    this.sql.exec('DELETE FROM projects WHERE name = ?', name);
  }
}

/** 128 random bits, as hex: a link's id (and its only secret). */
const newId = () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');

/** Constant-time comparison of the path's key with the password. */
function same(a, b) {
  const x = new TextEncoder().encode(a);
  const y = new TextEncoder().encode(b);
  let d = x.length ^ y.length;
  for (let i = 0; i < Math.max(x.length, y.length); i++) d |= (x[i] ?? 0) ^ (y[i] ?? 0);
  return d === 0;
}

const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === '/' || url.pathname === '') return new Response('EasyCAD connector. Add <this address>/mcp/<your password> in claude.ai → Settings → Connectors.\n');
    const stub = env.PROJECTS.get(env.PROJECTS.idFromName('projects'));
    // A link's project, for the app (any origin: the id is the secret, 128 random bits).
    const f = url.pathname.match(/^\/f\/([0-9a-f]{32})$/);
    if (f) {
      const text = await stub.link(f[1]);
      const cors = { 'access-control-allow-origin': '*', 'cache-control': 'no-store' };
      return text === null ? new Response('No such link (links last 30 days)', { status: 404, headers: cors }) : new Response(text, { headers: { ...cors, 'content-type': 'text/plain; charset=utf-8' } });
    }
    const d = url.pathname.match(/^\/d\/([0-9a-f]{32})(\/[^/]*)?$/);
    if (d) {
      const file = await stub.file(d[1]);
      if (!file) return new Response('No such file (files last 30 days)', { status: 404 });
      const type = /\.(gcode|txt)$/i.test(file.name) ? 'text/plain; charset=utf-8' : 'application/octet-stream';
      return new Response(file.data, { headers: { 'content-type': type, 'content-disposition': `attachment; filename="${file.name.replace(/[^\w.-]/g, '_')}"`, 'cache-control': 'no-store' } });
    }
    const m = url.pathname.match(/^\/mcp\/([^/]+)\/?$/);
    if (!m) return new Response('Not found', { status: 404 });
    if (!env.EASYCAD_PASSWORD) return new Response('The connector has no password set (EASYCAD_PASSWORD).', { status: 503 });
    if (!same(decodeURIComponent(m[1]), env.EASYCAD_PASSWORD)) return new Response('Wrong address', { status: 401 });
    if (request.method !== 'POST') return new Response('Method not allowed', { status: 405, headers: { allow: 'POST' } });

    const store = { list: () => stub.list(), get: (n) => stub.get(n), put: (n, t) => stub.put(n, t), remove: (n) => stub.remove(n), share: (t) => stub.share(t), keepFile: (n, b) => stub.keepFile(n, b) };
    const server = createServer({ engine, store, site: SITE, origin: url.origin });

    let body;
    try {
      body = await request.json();
    } catch {
      return json({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } }, 400);
    }
    if (Array.isArray(body)) {
      const out = (await Promise.all(body.map((b) => server.handle(b)))).filter(Boolean);
      return out.length ? json(out) : new Response(null, { status: 202 });
    }
    const out = await server.handle(body);
    return out ? json(out) : new Response(null, { status: 202 });
  },
};
