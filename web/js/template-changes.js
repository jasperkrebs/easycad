// Changing the app's templates from the app (docs/templates.md): make a project the new default
// of its template, save it as a new template, or take a template out of the gallery.
//
// The templates are files in the repository (web/templates/), deployed with the app, so the app
// can't write them itself. It files the change as a GitHub issue through the password-protected
// proxy (POST /template-change, agent-proxy/), with the file compressed into the issue. The
// Template change workflow (.github/workflows/template-change.yml) checks it opens and prints,
// commits it to main and deploys; it answers on the issue, which the app reads back.
//
// This module is pure (no DOM): the issue's text, reading it back, and applying a change to the
// template list (also run by the workflow, scripts/template-change.mjs).

/** Every template change starts with this. */
export const MARKER = '<!-- easycad-template-change v1';
/** The workflow's comments carry this. */
export const ANSWER = '<!-- easycad-template';
/** GitHub's limit for an issue's text is 65 536 characters; keep well inside it. */
export const MAX_BODY = 60000;

/** @typedef {'update' | 'add' | 'delete'} Action */
/** @typedef {{ action: Action, id: string, name: string, file: string, parent?: string }} Change a new template with a `parent` is a variant of it */
/** @typedef {{ templates: { id: string, name: string, parent?: string }[], removed: string[] }} TemplateIndex */

/**
 * A template's file name from its name: lower case, words joined by dashes.
 * @param {string} name
 */
export function templateId(name) {
  return String(name)
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/&/g, ' and ')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48)
    .replace(/-+$/, '');
}

/** A `param name =` line's start: the name, and where its value begins. */
const PARAM = /^\s*param\s+([A-Za-z_]\w*)\s*=\s*/;

/**
 * Where a param line's value ends: a number, true/false, a "string" or a [list] (brackets
 * balanced, strings inside skipped). -1 when the value isn't one of those.
 * @param {string} line
 * @param {number} at
 */
function valueEnd(line, at) {
  const simple = /^(?:-?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?|true|false|"(?:[^"\\]|\\.)*")/i.exec(line.slice(at));
  if (simple) return at + simple[0].length;
  if (line[at] !== '[') return -1;
  let depth = 0;
  for (let i = at; i < line.length; i++) {
    const c = line[i];
    if (c === '"') {
      for (i++; i < line.length && line[i] !== '"'; i++) if (line[i] === '\\') i++;
    } else if (c === '[') depth++;
    else if (c === ']' && --depth === 0) return i + 1;
  }
  return -1;
}

/**
 * The setting values a recipe's `param` lines hold, by name, as written.
 * @param {string} text
 */
function paramValues(text) {
  /** @type {Map<string, string>} */
  const out = new Map();
  for (const line of text.split('\n')) {
    const m = PARAM.exec(line);
    if (!m) continue;
    const end = valueEnd(line, m[0].length);
    if (end > 0) out.set(m[1], line.slice(m[0].length, end));
  }
  return out;
}

/**
 * The template's recipe with the project's setting values: each `param` the two have in common
 * takes the project's value; everything else (its range, label, the steps) stays the template's.
 * ("Only the values".)
 * @param {string} template
 * @param {string} project
 */
export function withValuesOf(template, project) {
  const values = paramValues(project);
  return template
    .split('\n')
    .map((line) => {
      const m = PARAM.exec(line);
      if (!m || !values.has(m[1])) return line;
      const end = valueEnd(line, m[0].length);
      return end < 0 ? line : line.slice(0, m[0].length) + values.get(m[1]) + line.slice(end);
    })
    .join('\n');
}

/** @param {Uint8Array} bytes */
function toBase64(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

/** @param {ReadableStream} stream */
async function bytesOf(stream) {
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/**
 * A file's text, compressed (deflate) and in base64, to travel inside an issue.
 * @param {string} text
 */
export async function packFile(text) {
  const stream = new Blob([new TextEncoder().encode(text)]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  return toBase64(await bytesOf(stream));
}

/**
 * The text back from `packFile`.
 * @param {string} packed
 */
export async function unpackFile(packed) {
  const bytes = Uint8Array.from(atob(packed), (c) => c.charCodeAt(0));
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  return new TextDecoder().decode(await bytesOf(stream));
}

const WHAT = {
  update: (/** @type {Change} */ c) => `Make this the new default of the “${c.name}” template.`,
  add: (/** @type {Change} */ c) => (c.parent ? `Add “${c.name}”, a variant of ${c.parent}.` : `Add a new template, “${c.name}”.`),
  delete: (/** @type {Change} */ c) => `Take the “${c.name}” template out of the gallery (its file stays, for projects made from it).`,
};

/**
 * The issue that asks for a change: its title and text. The name and file go in comments, so
 * only the workflow reads them.
 * @param {Change} change
 * @returns {Promise<{ title: string, body: string }>}
 */
export async function changeIssue(change) {
  const { action, id, name } = change;
  if (!(action in WHAT)) throw new Error(`unknown template change: ${action}`);
  if (!/^[a-z0-9][a-z0-9-]{0,62}$/.test(id)) throw new Error('a template needs a name with letters or digits');
  const cleanName = String(name).replace(/\s+/g, ' ').trim().slice(0, 60);
  if (!cleanName) throw new Error('a template needs a name');
  const parent = action === 'add' && change.parent ? change.parent : '';
  if (parent && (!/^[a-z0-9][a-z0-9-]{0,62}$/.test(parent) || parent === id)) throw new Error('a variant needs the template it was made from');
  const packed = action === 'delete' ? '' : await packFile(change.file);
  const body = [
    `${MARKER} action:${action} id:${id}${parent ? ` parent:${parent}` : ''} -->`,
    WHAT[action]({ ...change, name: cleanName }),
    '',
    'Filed by EasyCAD for the owner. The Template change workflow checks it, publishes it and answers here (docs/templates.md).',
    `<!-- name:${toBase64(new TextEncoder().encode(cleanName))} -->`,
    packed ? `<!-- file:${packed} -->` : '',
  ].join('\n');
  if (body.length > MAX_BODY) throw new Error('the template is too large to send');
  return { title: `Template: ${action} ${id}`, body };
}

/**
 * The change an issue asks for, or null when it isn't one.
 * @param {string} body
 * @returns {Promise<Change | null>}
 */
export async function parseChange(body) {
  const head = /^<!-- easycad-template-change v1 action:(update|add|delete) id:([a-z0-9][a-z0-9-]{0,62})(?: parent:([a-z0-9][a-z0-9-]{0,62}))? -->/.exec(String(body));
  if (!head) return null;
  const name = /<!-- name:([A-Za-z0-9+/=]+) -->/.exec(body)?.[1];
  const file = /<!-- file:([A-Za-z0-9+/=]+) -->/.exec(body)?.[1];
  const action = /** @type {Action} */ (head[1]);
  if (!name || (action !== 'delete' && !file)) return null;
  return {
    action,
    id: head[2],
    name: new TextDecoder().decode(Uint8Array.from(atob(name), (c) => c.charCodeAt(0))),
    file: file ? await unpackFile(file) : '',
    ...(head[3] && action === 'add' ? { parent: head[3] } : {}),
  };
}

/**
 * The template list after a change, or the reason it can't be made.
 * @param {TemplateIndex} index
 * @param {Change} change
 * @param {(id: string) => boolean} fileExists a file `web/templates/<id>.easycad` exists
 * @returns {{ index: TemplateIndex, write: boolean } | { error: string }}
 */
export function applyChange(index, change, fileExists) {
  const templates = index.templates.map((t) => ({ ...t }));
  const removed = [...(index.removed || [])];
  const at = templates.findIndex((t) => t.id === change.id);
  if (change.action === 'update') {
    if (at < 0) return { error: `there is no “${change.id}” template` };
    return { index: { templates, removed }, write: true };
  }
  if (change.action === 'add') {
    if (at >= 0 || removed.includes(change.id) || fileExists(change.id)) return { error: `a template “${change.id}” exists already: choose another name` };
    if (change.parent && !templates.some((t) => t.id === change.parent)) return { error: `there is no “${change.parent}” template to make a variant of` };
    templates.push({ id: change.id, name: change.name, ...(change.parent ? { parent: change.parent } : {}) });
    return { index: { templates, removed }, write: true };
  }
  if (at < 0) return { error: `there is no “${change.id}” template` };
  if (templates.length === 1) return { error: 'the last template can’t be taken out' };
  templates.splice(at, 1);
  removed.push(change.id);
  return { index: { templates, removed }, write: false };
}

/**
 * The template list as the file holds it: one template a line.
 * @param {TemplateIndex} index
 */
export function indexText(index) {
  const rows = index.templates.map((t) => `    ${JSON.stringify({ id: t.id, name: t.name, ...(t.parent ? { parent: t.parent } : {}) })}`);
  return `{\n  "templates": [\n${rows.join(',\n')}\n  ],\n  "removed": ${JSON.stringify(index.removed || [])}\n}\n`;
}

/**
 * Where a filed change has got to, from its issue and the workflow's comments:
 * waiting (filed), live (published), refused (not published, with the reason).
 * @param {{ state: string }} issue
 * @param {Array<{ body?: string }>} comments
 * @returns {{ status: 'waiting' | 'live' | 'refused', message: string, version: string }}
 */
export function changeStatus(issue, comments) {
  const last = [...comments].reverse().find((c) => String(c.body || '').includes(ANSWER));
  const body = String(last?.body || '');
  // Shown as plain text, inside a link to the issue: without the link to the workflow's log.
  const message = body.replace(/<!--[\s\S]*?-->/g, '').replace(/\s*\(\[log\]\([^)\s]*\)\)/g, '').trim().slice(0, 2000);
  const version = /<!-- easycad-template live: ([0-9a-f]{7,40}) -->/.exec(body)?.[1] || '';
  if (body.includes('<!-- easycad-template live')) return { status: 'live', message, version };
  if (body.includes('<!-- easycad-template refused')) return { status: 'refused', message, version: '' };
  if (issue.state === 'closed') return { status: 'refused', message: message || 'Closed without being published.', version: '' };
  return { status: 'waiting', message, version: '' };
}

/**
 * The gallery's order: each template, then its variants (a variant whose template was taken out
 * stands on its own).
 * @template {{ id: string, parent?: string }} T
 * @param {T[]} templates
 * @returns {{ t: T, variant: boolean }[]}
 */
export function galleryOrder(templates) {
  const ids = new Set(templates.map((t) => t.id));
  const isVariant = (t) => Boolean(t.parent && t.parent !== t.id && ids.has(t.parent));
  const out = [];
  for (const t of templates) {
    if (isVariant(t)) continue;
    out.push({ t, variant: false });
    for (const v of templates) if (isVariant(v) && v.parent === t.id) out.push({ t: v, variant: true });
  }
  return out;
}

/**
 * A template's versions, newest first, from GitHub's list of the commits that changed its file
 * (`GET /repos/{repo}/commits?path=web/templates/<id>.easycad`).
 * @param {Array<{ sha: string, commit: { message: string, author?: { date?: string }, committer?: { date?: string } } }>} commits
 * @returns {{ sha: string, date: string, what: string }[]}
 */
export function versionsOf(commits) {
  return (Array.isArray(commits) ? commits : [])
    .filter((c) => c && /^[0-9a-f]{40}$/.test(c.sha) && c.commit)
    .map((c) => ({
      sha: c.sha,
      date: String(c.commit.committer?.date || c.commit.author?.date || ''),
      what: String(c.commit.message || '')
        .split('\n')[0]
        .replace(/\s*\(from the app, #\d+\)$/, ' (from the app)')
        .slice(0, 120),
    }));
}

/**
 * Where GitHub keeps a template's file as it was at a version (or on the default branch).
 * @param {string} repo owner/name
 * @param {string} id
 * @param {string} [sha]
 */
export function versionUrls(repo, id, sha = '') {
  const path = `web/templates/${id}.easycad`;
  return {
    list: `https://api.github.com/repos/${repo}/commits?path=${encodeURIComponent(path)}&per_page=30`,
    file: `https://raw.githubusercontent.com/${repo}/${sha || 'HEAD'}/${path}`,
  };
}
