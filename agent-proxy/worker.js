// EasyCAD's AI proxy: a tiny Cloudflare Worker that holds the Claude API key, so the key never
// reaches a browser, the website or the public repo. The app sends its password; the proxy
// checks it, then forwards the request to the Claude API with the key and streams the answer
// straight back.
//
// Secrets (set by CI from GitHub repository secrets; never written in any file):
//   ANTHROPIC_API_KEY  the Claude API key
//   EASYCAD_PASSWORD   the password the app asks for
// Variable (wrangler.toml, filled in by CI): ALLOWED_ORIGINS, the web pages allowed to call it.
//
// It only forwards what the app needs: the Messages API (and token counting), for EasyCAD's
// three models, with a cap on max_tokens and on the request size. A wrong password waits a
// moment before answering, so guessing is slow.
//
// It also files the in-app agent's feature requests as GitHub issues (POST /feature-request),
// when two more settings exist: the secret GITHUB_TOKEN (a fine-grained token that may only
// write issues in EasyCAD's repo) and the variable GITHUB_REPO ("owner/name", set by CI). A
// Claude Code session builds what they ask for (docs/feature-requests.md).

const API = 'https://api.anthropic.com';
const PATHS = new Set(['/v1/messages', '/v1/messages/count_tokens']);
const MODELS = new Set(['claude-sonnet-5-5', 'claude-opus-5-5', 'claude-haiku-5-5']);
const MAX_TOKENS = 64000;
const MAX_BODY_BYTES = 8 * 1024 * 1024; // room for a few rendered views
const FORWARD = ['anthropic-version', 'anthropic-beta'];
const EXPOSE = ['request-id', 'retry-after', 'content-type'];
const WRONG_PASSWORD_DELAY_MS = 800;
/**
 * The Claude API refused the proxy's own key (revoked, or an old one put back): not the app's
 * password, so not a 401, which the app reads as "wrong password". 424: the request failed
 * because what it depends on did.
 */
const KEY_REFUSED = 424;
const GITHUB_API = 'https://api.github.com';
/** Open feature requests at most; more wait until some are built. */
const MAX_OPEN_REQUESTS = 5;
/** Every request the app files starts with this (docs/feature-requests.md). */
const REQUEST_MARKER = '<!-- easycad-feature-request v1';
const MAX_TITLE = 140;
const MAX_ISSUE_BODY = 20000;
/** Template changes from the app (docs/templates.md): the marker, their size and how many may wait. */
const CHANGE_MARKER = '<!-- easycad-template-change v1';
const MAX_CHANGE_BODY = 60000;
const MAX_OPEN_CHANGES = 10;

export default {
  /**
   * @param {Request} request
   * @param {{ ANTHROPIC_API_KEY?: string, EASYCAD_PASSWORD?: string, ALLOWED_ORIGINS?: string, GITHUB_TOKEN?: string, GITHUB_REPO?: string }} env
   */
  async fetch(request, env) {
    const url = new URL(request.url);
    const origin = request.headers.get('Origin');
    const allowed = !origin || origins(env).includes(origin);
    const cors = corsHeaders(origin, allowed, request);

    if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: cors });
    if (request.method === 'GET' && url.pathname === '/') {
      return json({ ok: true, service: 'easycad-agent' }, 200, cors);
    }
    if (!allowed) return failure(403, 'permission_error', 'this page may not use the EasyCAD proxy', cors);
    if (!env.ANTHROPIC_API_KEY || !env.EASYCAD_PASSWORD) {
      return failure(500, 'api_error', 'the proxy has no API key or password yet: set both secrets (docs/api-key.md)', cors);
    }
    if (!(await passwordMatches(request, env.EASYCAD_PASSWORD))) {
      await new Promise((r) => setTimeout(r, WRONG_PASSWORD_DELAY_MS));
      return failure(401, 'authentication_error', 'wrong password', cors);
    }
    // The password is right; the check also asks the Claude API whether it takes the key (listing
    // one model costs nothing).
    if (request.method === 'POST' && url.pathname === '/check') {
      let models;
      try {
        models = await fetch(`${API}/v1/models?limit=1`, { headers: { 'x-api-key': env.ANTHROPIC_API_KEY, 'anthropic-version': '2023-06-01' } });
      } catch {
        return failure(502, 'api_error', 'the Claude API could not be reached', cors);
      }
      if (models.status === 401) return keyRefused(cors);
      return json({ ok: true }, 200, cors);
    }
    if (request.method === 'POST' && url.pathname === '/feature-request') return fileFeatureRequest(request, env, cors);
    if (request.method === 'POST' && url.pathname === '/template-change') return fileTemplateChange(request, env, cors);
    if (request.method !== 'POST' || !PATHS.has(url.pathname)) {
      return failure(404, 'not_found_error', `the proxy only forwards ${[...PATHS].join(' and ')}`, cors);
    }

    if (Number(request.headers.get('content-length') || 0) > MAX_BODY_BYTES) {
      return failure(413, 'request_too_large', 'the request is too large', cors);
    }
    const text = await request.text();
    if (text.length > MAX_BODY_BYTES) return failure(413, 'request_too_large', 'the request is too large', cors);
    let body;
    try {
      body = JSON.parse(text);
    } catch {
      return failure(400, 'invalid_request_error', 'the request is not JSON', cors);
    }
    if (!body || typeof body !== 'object' || !MODELS.has(body.model)) {
      return failure(400, 'invalid_request_error', `the proxy only allows ${[...MODELS].join(', ')}`, cors);
    }
    if (url.pathname === '/v1/messages') {
      const max = body.max_tokens;
      if (!Number.isInteger(max) || max < 0 || max > MAX_TOKENS) {
        return failure(400, 'invalid_request_error', `max_tokens must be a whole number up to ${MAX_TOKENS}`, cors);
      }
    }

    const headers = new Headers({ 'x-api-key': env.ANTHROPIC_API_KEY, 'content-type': 'application/json' });
    for (const name of FORWARD) {
      const value = request.headers.get(name);
      if (value) headers.set(name, value);
    }
    if (!headers.has('anthropic-version')) headers.set('anthropic-version', '2023-06-01');

    let upstream;
    try {
      upstream = await fetch(API + url.pathname + url.search, { method: 'POST', headers, body: text });
    } catch {
      return failure(502, 'api_error', 'the Claude API could not be reached', cors);
    }
    if (upstream.status === 401) return keyRefused(cors);
    // Stream the answer through untouched: the app reads the server-sent events as they come.
    const out = new Headers(cors);
    for (const name of EXPOSE) {
      const value = upstream.headers.get(name);
      if (value) out.set(name, value);
    }
    return new Response(upstream.body, { status: upstream.status, headers: out });
  },
};

/**
 * Files a feature request as an issue labelled `feature-request` in EasyCAD's repo. The app
 * writes the title and body (web/js/requests.js); this checks them, refuses a sixth open request
 * and answers with the existing issue when one with the same title is still open.
 * @param {Request} request
 * @param {{ GITHUB_TOKEN?: string, GITHUB_REPO?: string }} env
 * @param {Record<string, string>} cors
 */
async function fileFeatureRequest(request, env, cors) {
  const repo = String(env.GITHUB_REPO || '');
  if (!env.GITHUB_TOKEN || !/^[\w.-]+\/[\w.-]+$/.test(repo)) {
    return failure(501, 'not_configured', 'feature requests are not set up on this proxy (docs/feature-requests.md)', cors);
  }
  let body;
  try {
    body = JSON.parse(await request.text());
  } catch {
    return failure(400, 'invalid_request_error', 'the request is not JSON', cors);
  }
  const title = typeof body?.title === 'string' ? body.title.trim() : '';
  const text = typeof body?.body === 'string' ? body.body : '';
  if (title.length < 3 || title.length > MAX_TITLE || /[\r\n]/.test(title)) {
    return failure(400, 'invalid_request_error', `the title must be one line of 3 to ${MAX_TITLE} characters`, cors);
  }
  if (!text.startsWith(REQUEST_MARKER) || text.length > MAX_ISSUE_BODY) {
    return failure(400, 'invalid_request_error', 'not a feature request from the EasyCAD app', cors);
  }
  const headers = {
    Authorization: `Bearer ${env.GITHUB_TOKEN}`,
    Accept: 'application/vnd.github+json',
    'X-GitHub-Api-Version': '2022-11-28',
    'User-Agent': 'easycad-agent',
  };
  let open;
  try {
    const r = await fetch(`${GITHUB_API}/repos/${repo}/issues?labels=feature-request&state=open&per_page=100`, { headers });
    if (!r.ok) return failure(502, 'api_error', `GitHub answered ${r.status} when listing requests`, cors);
    open = (await r.json()).filter((i) => !i.pull_request);
  } catch {
    return failure(502, 'api_error', 'GitHub could not be reached', cors);
  }
  const same = open.find((i) => String(i.title).toLowerCase() === title.toLowerCase());
  if (same) return json({ number: same.number, url: same.html_url, duplicate: true }, 200, cors);
  if (open.length >= MAX_OPEN_REQUESTS) {
    return failure(429, 'rate_limit_error', `there are already ${open.length} open feature requests; wait until some are built`, cors);
  }
  try {
    const r = await fetch(`${GITHUB_API}/repos/${repo}/issues`, {
      method: 'POST',
      headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify({ title, body: text, labels: ['feature-request'] }),
    });
    if (!r.ok) return failure(502, 'api_error', `GitHub answered ${r.status} when filing the request`, cors);
    const issue = await r.json();
    return json({ number: issue.number, url: issue.html_url }, 201, cors);
  } catch {
    return failure(502, 'api_error', 'GitHub could not be reached', cors);
  }
}

/**
 * Files a template change from the app (web/js/template-changes.js) as an issue labelled
 * `template-change`; the Template change workflow publishes it (docs/templates.md).
 * @param {Request} request
 * @param {{ GITHUB_TOKEN?: string, GITHUB_REPO?: string }} env
 * @param {Record<string, string>} cors
 */
async function fileTemplateChange(request, env, cors) {
  const repo = String(env.GITHUB_REPO || '');
  if (!env.GITHUB_TOKEN || !/^[\w.-]+\/[\w.-]+$/.test(repo)) {
    return failure(501, 'not_configured', 'template changes are not set up on this proxy (docs/templates.md)', cors);
  }
  let body;
  try {
    body = JSON.parse(await request.text());
  } catch {
    return failure(400, 'invalid_request_error', 'the request is not JSON', cors);
  }
  const title = typeof body?.title === 'string' ? body.title : '';
  const text = typeof body?.body === 'string' ? body.body : '';
  if (!/^Template: (update|add|delete) [a-z0-9][a-z0-9-]{0,62}$/.test(title) || !text.startsWith(CHANGE_MARKER) || text.length > MAX_CHANGE_BODY) {
    return failure(400, 'invalid_request_error', 'not a template change from the EasyCAD app', cors);
  }
  const headers = {
    Authorization: `Bearer ${env.GITHUB_TOKEN}`,
    Accept: 'application/vnd.github+json',
    'X-GitHub-Api-Version': '2022-11-28',
    'User-Agent': 'easycad-agent',
  };
  try {
    const r = await fetch(`${GITHUB_API}/repos/${repo}/issues?labels=template-change&state=open&per_page=100`, { headers });
    if (!r.ok) return failure(502, 'api_error', `GitHub answered ${r.status} when listing template changes`, cors);
    const open = (await r.json()).filter((i) => !i.pull_request);
    if (open.length >= MAX_OPEN_CHANGES) {
      return failure(429, 'rate_limit_error', `${open.length} template changes are still being published; wait until some are live`, cors);
    }
    const made = await fetch(`${GITHUB_API}/repos/${repo}/issues`, {
      method: 'POST',
      headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify({ title, body: text, labels: ['template-change'] }),
    });
    if (!made.ok) return failure(502, 'api_error', `GitHub answered ${made.status} when filing the change`, cors);
    const issue = await made.json();
    return json({ number: issue.number, url: issue.html_url }, 201, cors);
  } catch {
    return failure(502, 'api_error', 'GitHub could not be reached', cors);
  }
}

/** The pages allowed to call the proxy (wrangler.toml / CI). */
function origins(env) {
  return String(env.ALLOWED_ORIGINS || '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
}

function corsHeaders(origin, allowed, request) {
  /** @type {Record<string, string>} */
  const headers = { Vary: 'Origin' };
  if (origin && allowed) {
    headers['Access-Control-Allow-Origin'] = origin;
    headers['Access-Control-Allow-Methods'] = 'GET, POST, OPTIONS';
    headers['Access-Control-Allow-Headers'] =
      request.headers.get('Access-Control-Request-Headers') || 'authorization, content-type, anthropic-version, anthropic-beta';
    headers['Access-Control-Expose-Headers'] = EXPOSE.join(', ');
    headers['Access-Control-Max-Age'] = '86400';
  }
  return headers;
}

/**
 * Compares the password from `Authorization: Bearer …` with the secret in constant time:
 * both are hashed first, so neither the length nor the first wrong character leaks.
 */
async function passwordMatches(request, secret) {
  const header = request.headers.get('Authorization') || '';
  const given = header.startsWith('Bearer ') ? header.slice(7) : '';
  const [a, b] = await Promise.all([sha256(given), sha256(secret)]);
  let diff = given.length === 0 ? 1 : 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

async function sha256(text) {
  return new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)));
}

function json(data, status, headers) {
  return new Response(JSON.stringify(data), { status, headers: { ...headers, 'content-type': 'application/json' } });
}

/** The Claude API refused the proxy's key: say which secret to replace. */
function keyRefused(headers) {
  return failure(KEY_REFUSED, 'api_key_refused', "the Claude API refused the proxy's API key: replace the ANTHROPIC_API_KEY secret (docs/api-key.md)", headers);
}

/** An error in the Claude API's own format, so the app's SDK reports it like any API error. */
function failure(status, type, message, headers) {
  return json({ type: 'error', error: { type, message } }, status, headers);
}
