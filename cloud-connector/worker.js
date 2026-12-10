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
  }
  /** A copy of a project for an "Open in EasyCAD" link; links older than 30 days go. */
  share(text) {
    const id = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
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
    const m = url.pathname.match(/^\/mcp\/([^/]+)\/?$/);
    if (!m) return new Response('Not found', { status: 404 });
    if (!env.EASYCAD_PASSWORD) return new Response('The connector has no password set (EASYCAD_PASSWORD).', { status: 503 });
    if (!same(decodeURIComponent(m[1]), env.EASYCAD_PASSWORD)) return new Response('Wrong address', { status: 401 });
    if (request.method !== 'POST') return new Response('Method not allowed', { status: 405, headers: { allow: 'POST' } });

    const store = { list: () => stub.list(), get: (n) => stub.get(n), put: (n, t) => stub.put(n, t), remove: (n) => stub.remove(n), share: (t) => stub.share(t) };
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
