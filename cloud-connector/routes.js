// The connector's web addresses, the same on Cloudflare (worker.js) and on a computer of your
// own (node.mjs): `/mcp/<password>` (MCP for claude.ai), `/f/<id>` (a project for the app's
// "Open in EasyCAD" link), `/d/<id>/<file>` (a download: G-code, a render). docs/agents.md.

/**
 * @typedef {import('./server.js').Store & {
 *   link: (id: string) => Promise<string | null>,
 *   file: (id: string) => Promise<{ name: string, data: Uint8Array } | null>,
 * }} RouteStore
 */

/** Constant-time comparison of the address's key with the password. */
export function same(a, b) {
  const x = new TextEncoder().encode(a);
  const y = new TextEncoder().encode(b);
  let d = x.length ^ y.length;
  for (let i = 0; i < Math.max(x.length, y.length); i++) d |= (x[i] ?? 0) ^ (y[i] ?? 0);
  return d === 0;
}

const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

/** A file's download type. */
export function typeOf(name) {
  if (/\.(gcode|txt)$/i.test(name)) return 'text/plain; charset=utf-8';
  if (/\.png$/i.test(name)) return 'image/png';
  if (/\.jpe?g$/i.test(name)) return 'image/jpeg';
  return 'application/octet-stream';
}

/**
 * Answers one request.
 * @param {Request} request
 * @param {{ password: string, store: RouteStore, server: () => { handle: (m: any) => Promise<any> } }} o
 */
export async function route(request, { password, store, server }) {
  const url = new URL(request.url);
  if (url.pathname === '/' || url.pathname === '') return new Response('EasyCAD connector. Add <this address>/mcp/<your password> in claude.ai → Settings → Connectors.\n');
  // A link's project, for the app (any origin: the id is the secret, 128 random bits).
  const f = url.pathname.match(/^\/f\/([0-9a-f]{32})$/);
  if (f) {
    const text = await store.link(f[1]);
    const cors = { 'access-control-allow-origin': '*', 'cache-control': 'no-store' };
    return text === null ? new Response('No such link (links last 30 days)', { status: 404, headers: cors }) : new Response(text, { headers: { ...cors, 'content-type': 'text/plain; charset=utf-8' } });
  }
  const d = url.pathname.match(/^\/d\/([0-9a-f]{32})(\/[^/]*)?$/);
  if (d) {
    const file = await store.file(d[1]);
    if (!file) return new Response('No such file (files last 30 days)', { status: 404 });
    // Pictures show in the browser; G-code and the rest download.
    const shown = /\.(png|jpe?g)$/i.test(file.name);
    return new Response(file.data, { headers: { 'content-type': typeOf(file.name), 'content-disposition': `${shown ? 'inline' : 'attachment'}; filename="${file.name.replace(/[^\w.-]/g, '_')}"`, 'cache-control': 'no-store' } });
  }
  const m = url.pathname.match(/^\/mcp\/([^/]+)\/?$/);
  if (!m) return new Response('Not found', { status: 404 });
  if (!password) return new Response('The connector has no password set (EASYCAD_PASSWORD).', { status: 503 });
  let key = '';
  try {
    key = decodeURIComponent(m[1]);
  } catch {
    key = '';
  }
  if (!same(key, password)) return new Response('Wrong address', { status: 401 });
  if (request.method !== 'POST') return new Response('Method not allowed', { status: 405, headers: { allow: 'POST' } });

  let body;
  try {
    body = await request.json();
  } catch {
    return json({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } }, 400);
  }
  const s = server();
  if (Array.isArray(body)) {
    const out = (await Promise.all(body.map((b) => s.handle(b)))).filter(Boolean);
    return out.length ? json(out) : new Response(null, { status: 202 });
  }
  const out = await s.handle(body);
  return out ? json(out) : new Response(null, { status: 202 });
}
