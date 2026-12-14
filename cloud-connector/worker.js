// The claude.ai connector on Cloudflare Workers: the engine (WebAssembly), the projects in a
// Durable Object's SQLite, and the MCP endpoint at /mcp/<EASYCAD_PASSWORD>. server.js has the
// tools; docs/agents.md how to add it in claude.ai.

import { DurableObject } from 'cloudflare:workers';
import * as engine from '../web/pkg/easycad_wasm.js';
import wasm from '../web/pkg/easycad_wasm_bg.wasm';
import { route } from './routes.js';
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

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const stub = env.PROJECTS.get(env.PROJECTS.idFromName('projects'));
    const store = {
      list: () => stub.list(),
      get: (n) => stub.get(n),
      put: (n, t) => stub.put(n, t),
      remove: (n) => stub.remove(n),
      share: (t) => stub.share(t),
      keepFile: (n, b) => stub.keepFile(n, b),
      link: (id) => stub.link(id),
      file: (id) => stub.file(id),
    };
    // Feature requests go through the AI proxy (its GitHub token), when CI gave its address.
    const requests = env.AGENT_URL ? { proxy: env.AGENT_URL, password: env.EASYCAD_PASSWORD, repo: env.GITHUB_REPO || '' } : { repo: env.GITHUB_REPO || '' };
    return route(request, { password: env.EASYCAD_PASSWORD || '', store, server: () => createServer({ engine, store, site: SITE, origin: url.origin, requests }) });
  },
};
