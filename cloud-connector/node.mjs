#!/usr/bin/env node
// The connector on a computer of your own (the owner's MacBook; any Mac, Linux or Windows
// computer with Node 20+): the same tools and addresses as on Cloudflare (server.js, routes.js),
// with projects and downloads as files in ~/.easycad/server, and renders on this computer's
// graphics card (renderer.mjs). claude.ai reaches it through a tunnel (Tailscale Funnel or
// Cloudflare Tunnel). docs/mac-server.md.
//
//   node cloud-connector/node.mjs            (the settings: ~/.easycad/server.json)
//
// server.json: { "password": "…", "port": 8787, "publicUrl": "https://….ts.net",
//                "render": true, "agentUrl": "https://easycad-agent….workers.dev" }

import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as engine from '../web/pkg/easycad_wasm.js';
import { route } from './routes.js';
import { createServer } from './server.js';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const SITE = process.env.EASYCAD_URL || 'https://jasperkrebs.github.io/easycad/';
const log = (...a) => process.stderr.write(`[easycad] ${new Date().toISOString().slice(0, 19)} ${a.join(' ')}\n`);

/** The settings: ~/.easycad/server.json, then the environment. */
export function settings(env = process.env, home = os.homedir()) {
  const file = env.EASYCAD_SERVER_CONFIG || path.join(home, '.easycad', 'server.json');
  let c = {};
  try {
    c = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    c = {};
  }
  return {
    password: String(env.EASYCAD_PASSWORD || c.password || ''),
    port: Number(env.PORT || c.port || 8787),
    host: String(env.EASYCAD_HOST || c.host || '127.0.0.1'),
    publicUrl: String(env.EASYCAD_PUBLIC_URL || c.publicUrl || '').replace(/\/+$/, ''),
    dir: String(env.EASYCAD_DATA || c.dir || path.join(home, '.easycad', 'server')),
    render: (env.EASYCAD_RENDER ?? c.render ?? true) !== false && env.EASYCAD_RENDER !== '0',
    agentUrl: String(env.EASYCAD_AGENT_URL || c.agentUrl || ''),
    repo: String(c.repo || 'jasperkrebs/easycad'),
  };
}

const DAY = 864e5;
const hex = (n) => [...crypto.getRandomValues(new Uint8Array(n))].map((b) => b.toString(16).padStart(2, '0')).join('');

/**
 * Projects, links and downloads as files:
 *   projects/<name>.easycad · links/<id>.easycad · files/<id>/<name>
 * Links and downloads go after 30 days.
 * @param {string} dir
 */
export function fileStore(dir) {
  const at = (...p) => path.join(dir, ...p);
  for (const d of ['projects', 'links', 'files']) fs.mkdirSync(at(d), { recursive: true });
  // A project's name is checked (server.js projectName); its file name is it, made safe.
  const fileOf = (name) => at('projects', `${encodeURIComponent(name)}.easycad`);
  const sweep = (sub) => {
    for (const f of fs.readdirSync(at(sub))) {
      const p = at(sub, f);
      try {
        if (Date.now() - fs.statSync(p).mtimeMs > 30 * DAY) fs.rmSync(p, { recursive: true, force: true });
      } catch {
        // gone
      }
    }
  };
  /** Written whole or not at all (a power cut mid-write keeps the old file). */
  const writeSafe = (p, data) => {
    fs.writeFileSync(`${p}.tmp`, data);
    fs.renameSync(`${p}.tmp`, p);
  };
  return {
    async list() {
      return fs
        .readdirSync(at('projects'))
        .filter((f) => f.endsWith('.easycad'))
        .map((f) => ({ name: decodeURIComponent(f.slice(0, -8)), updated: fs.statSync(at('projects', f)).mtimeMs }))
        .sort((a, b) => b.updated - a.updated);
    },
    async get(name) {
      try {
        return fs.readFileSync(fileOf(name), 'utf8');
      } catch {
        return null;
      }
    },
    async put(name, text) {
      writeSafe(fileOf(name), text);
    },
    async remove(name) {
      fs.rmSync(fileOf(name), { force: true });
    },
    async share(text) {
      sweep('links');
      const id = hex(16);
      writeSafe(at('links', `${id}.easycad`), text);
      return id;
    },
    async link(id) {
      if (!/^[0-9a-f]{32}$/.test(id)) return null;
      try {
        return fs.readFileSync(at('links', `${id}.easycad`), 'utf8');
      } catch {
        return null;
      }
    },
    async keepFile(name, data) {
      sweep('files');
      const id = hex(16);
      fs.mkdirSync(at('files', id));
      writeSafe(at('files', id, path.basename(name)), data);
      return id;
    },
    async file(id) {
      if (!/^[0-9a-f]{32}$/.test(id)) return null;
      try {
        const [name] = fs.readdirSync(at('files', id)).filter((f) => !f.endsWith('.tmp'));
        return name ? { name, data: new Uint8Array(fs.readFileSync(at('files', id, name))) } : null;
      } catch {
        return null;
      }
    },
  };
}

/** A Node request as a web Request (routes.js works with those). */
async function webRequest(req, base) {
  const chunks = [];
  let size = 0;
  for await (const c of req) {
    size += c.length;
    if (size > 8 * 1024 * 1024) throw new Error('too large');
    chunks.push(c);
  }
  const headers = new Headers();
  for (const [k, v] of Object.entries(req.headers)) if (typeof v === 'string') headers.set(k, v);
  return new Request(new URL(req.url || '/', base), { method: req.method, headers, body: ['GET', 'HEAD'].includes(req.method || '') ? undefined : Buffer.concat(chunks) });
}

export async function main() {
  const c = settings();
  if (!c.password || c.password.length < 12) {
    log(`No password, or a short one: set "password" (12 characters or more) in ~/.easycad/server.json. It's the last part of the connector's address.`);
    process.exit(1);
  }
  const wasm = path.join(ROOT, 'web', 'pkg', 'easycad_wasm_bg.wasm');
  if (!fs.existsSync(wasm)) {
    log('No engine in web/pkg: run cloud-connector/mac/update.sh (it downloads it from the site).');
    process.exit(1);
  }
  engine.initSync({ module: fs.readFileSync(wasm) });
  const store = fileStore(c.dir);
  let renderer = null;
  if (c.render) {
    const { createRenderer } = await import('./renderer.mjs');
    renderer = createRenderer(store, { log });
  }
  // Feature requests go through the app's AI proxy: its address from the site, unless set here.
  if (!c.agentUrl) {
    try {
      const r = await fetch(new URL('config.json', SITE), { cache: 'no-store' });
      c.agentUrl = String((await r.json()).agentUrl || '');
    } catch {
      c.agentUrl = '';
    }
  }
  const requests = c.agentUrl ? { proxy: c.agentUrl, password: c.password, repo: c.repo } : { repo: c.repo };
  const server = http.createServer(async (req, res) => {
    const t0 = Date.now();
    try {
      // The public address (the tunnel's) for links; else as the request came.
      const base = c.publicUrl || `${req.headers['x-forwarded-proto'] || 'http'}://${req.headers['x-forwarded-host'] || req.headers.host || `localhost:${c.port}`}`;
      const request = await webRequest(req, base);
      const response = await route(request, { password: c.password, store, server: () => createServer({ engine, store, site: SITE, origin: base, renderer, requests }) });
      res.writeHead(response.status, Object.fromEntries(response.headers));
      res.end(Buffer.from(await response.arrayBuffer()));
      // Never the address itself: it holds the password.
      log(req.method, (req.url || '').replace(/^\/mcp\/[^/?]+/, '/mcp/…'), response.status, `${Date.now() - t0} ms`);
    } catch (err) {
      log('error', err?.message || err);
      if (!res.headersSent) res.writeHead(500, { 'content-type': 'text/plain' });
      res.end('Server error');
    }
  });
  server.listen(c.port, c.host, () => log(`EasyCAD connector on http://${c.host}:${c.port}${c.publicUrl ? `, public at ${c.publicUrl}/mcp/<password>` : ''}; projects in ${c.dir}; renders ${renderer ? 'on' : 'off'}`));
  const quit = () => {
    renderer?.close();
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(0), 3000).unref();
  };
  process.on('SIGTERM', quit);
  process.on('SIGINT', quit);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) main();
