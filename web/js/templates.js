// Telling when a project's template has been improved since the project was started from it
// (app.js offers to update it, keeping the project's setting values), and the note a saved
// project file starts with, for whoever (or whichever AI) gets the file.

/**
 * The templates a new project starts from (the app's gallery, and the claude.ai connector's), in
 * their order: `web/templates/index.json`, so templates can be added, changed and taken out of
 * the gallery from the app (docs/templates.md) without touching the code. Filled in place by
 * `loadTemplates`; a template taken out keeps its file, so projects made from it still find it.
 * A variant names the template it was made from (`parent`): the gallery shows it with that one.
 * @type {{ id: string, name: string, parent?: string }[]}
 */
export const TEMPLATES = [];

/**
 * The template list from an `index.json`'s text (bad entries left out).
 * @param {string} text
 * @returns {{ id: string, name: string, parent?: string }[]}
 */
export function parseTemplateIndex(text) {
  const list = JSON.parse(text)?.templates;
  if (!Array.isArray(list)) throw new Error('index.json has no template list');
  return list
    .filter((t) => t && /^[a-z0-9][a-z0-9-]{0,62}$/.test(String(t.id)) && typeof t.name === 'string' && t.name.trim())
    .map((t) => ({ id: String(t.id), name: t.name.trim(), ...(typeof t.parent === 'string' && /^[a-z0-9][a-z0-9-]{0,62}$/.test(t.parent) && t.parent !== t.id ? { parent: String(t.parent) } : {}) }));
}

/**
 * Reads the template list (`templates/index.json` next to the page) into TEMPLATES.
 * @param {(url: string) => Promise<Response>} [get]
 */
export async function loadTemplates(get = (u) => globalThis.fetch(u, { cache: 'no-cache' })) {
  const r = await get('templates/index.json');
  if (!r.ok) throw new Error(`the template list: ${r.status}`);
  TEMPLATES.splice(0, TEMPLATES.length, ...parseTemplateIndex(await r.text()));
  return TEMPLATES;
}

/**
 * A recipe with its settings' values left out (and spacing evened out): what a template and a
 * project made from it still have in common after the sliders have moved.
 * @param {string} text
 */
export function withoutValues(text) {
  return withoutParts(text)
    .split('\n')
    .map((l) => l.replace(/^(\s*param\s+[A-Za-z_]\w*\s*=)\s*(?:"(?:[^"\\]|\\.)*"(?=\s*"))?[^"\n]*/, '$1'))
    .join('\n')
    .replace(/[ \t]+/g, ' ')
    .replace(/ +$/gm, '')
    .trim();
}

/**
 * The recipe's `part` statements (`part tube = shade(…)`, over as many lines as its brackets
 * take), in order: a project's own shades, like its setting values.
 * @param {string} text
 * @returns {string[]}
 */
export function partStatements(text) {
  const out = [];
  const re = /^part\s/gm;
  let m;
  while ((m = re.exec(text))) {
    let depth = 0;
    let i = m.index;
    for (; i < text.length; i++) {
      const c = text[i];
      if (c === '"') {
        for (i++; i < text.length && text[i] !== '"'; i++) if (text[i] === '\\') i++;
      } else if (c === '(' || c === '[') depth++;
      else if (c === ')' || c === ']') depth--;
      else if (c === '\n' && depth <= 0) break;
    }
    out.push(text.slice(m.index, i));
    re.lastIndex = i;
  }
  return out;
}

/**
 * The recipe without its `part` statements (and the blank lines they leave).
 * @param {string} text
 */
export function withoutParts(text) {
  let out = text;
  for (const p of partStatements(text)) out = out.replace(p, '');
  return out.replace(/\n{3,}/g, '\n\n');
}

/**
 * A template's new version with a project's own parts in place of the template's.
 * @param {string} template
 * @param {string} project
 */
export function withPartsOf(template, project) {
  const mine = partStatements(project);
  if (!partStatements(template).length || !mine.length) return template;
  return `${withoutParts(template).trimEnd()}\n\n${mine.join('\n')}\n`;
}

/**
 * The project name a recipe gives itself (its `project "…"` line).
 * @param {string} text
 */
export function projectOf(text) {
  return (text.match(/^project\s+"((?:[^"\\]|\\.)*)"/m) || [])[1] || '';
}

/**
 * A short fingerprint of a text, to remember which version of a template was turned down.
 * @param {string} text
 */
export function fingerprint(text) {
  let h = 5381;
  for (let i = 0; i < text.length; i++) h = ((h * 33) ^ text.charCodeAt(i)) >>> 0;
  return h.toString(36);
}

/** The note's lines start with this; opening a file leaves them out again. */
const NOTE = '#|';

/**
 * The note a saved project file starts with: what the file is and how to change it with an AI.
 * @param {string} site where EasyCAD runs
 */
export function fileNote(site) {
  return [
    `EasyCAD project (${site}). This file is the whole project: the recipe, with each setting's`,
    'value in its `param` line.',
    'For an AI: change the recipe text and give back the whole file. A `param` line is a slider in',
    'the settings window; `group` lines sort them; comments start with #. For the language and',
    'every step with its inputs, paste in the text from "Copy for AI" on EasyCAD\'s Recipe tab.',
    'To use it: EasyCAD, Settings, Open. (Lines starting with #| are this note; EasyCAD leaves them',
    'out when it opens the file. A line starting with #~ colors holds the 3D view\'s colours, one',
    'starting with #~ printer the printer\'s settings.)',
  ]
    .map((l) => `${NOTE} ${l}`)
    .join('\n');
}

/**
 * A project file with its note (and the blank line after it) left out.
 * @param {string} text
 */
export function withoutFileNote(text) {
  const lines = text.split('\n');
  let i = 0;
  while (i < lines.length && lines[i].startsWith(NOTE)) i++;
  if (i === 0) return text;
  while (i < lines.length && !lines[i].trim()) i++;
  return lines.slice(i).join('\n');
}

/** The project file's line holding the 3D view's custom colours (a comment to the recipe). */
const COLORS = '#~ colors ';

/**
 * The line that keeps the view's custom colours in a project file.
 * @param {unknown} colors
 */
export function colorsLine(colors) {
  return `${COLORS}${JSON.stringify(colors)}`;
}

/**
 * A project file's view colours (from its `#~ colors` line), and the text without that line.
 * @param {string} text
 * @returns {{ text: string, colors: any }}
 */
export function withoutColors(text) {
  const { text: rest, value } = withoutLine(text, COLORS);
  return { text: rest, colors: value };
}

/** The project file's line holding the Render's batch plan (its setups, without their beads). */
const BATCH = '#~ batch ';

/**
 * The line that keeps the batch plan in a project file: each setup's name, render settings and
 * what makes its picture (the recipe, looks, hidden parts, how far apart), recipes once each.
 * @param {any} plan
 */
export function batchPlanLine(plan) {
  return `${BATCH}${JSON.stringify(plan)}`;
}

/**
 * A project file's batch plan (its `#~ batch` line), and the text without that line.
 * @param {string} text
 * @returns {{ text: string, plan: any }}
 */
export function withoutBatch(text) {
  const { text: rest, value } = withoutLine(text, BATCH);
  return { text: rest, plan: value && typeof value === 'object' && Array.isArray(value.setups) ? value : null };
}

/** The project file's line holding the printer's settings (a comment to the recipe). */
const PRINTER = '#~ printer ';

/**
 * The line that keeps the printer's settings in a project file: which printer, and each of its
 * settings by key (as the Print tab's fields have them), and the scale the print is saved at
 * (a factor: 0.1 is 1:10; only when it isn't 1).
 * @param {string} printer the printer's id
 * @param {Record<string, unknown>} settings
 * @param {number} [scale]
 */
export function printerLine(printer, settings, scale = 1) {
  return `${PRINTER}${JSON.stringify(scale !== 1 ? { printer, settings, scale } : { printer, settings })}`;
}

/**
 * A project file's printer settings (from its `#~ printer` line), and the text without that line.
 * @param {string} text
 * @returns {{ text: string, printer: { printer: string, settings: Record<string, unknown>, scale?: number } | null }}
 */
export function withoutPrinter(text) {
  const { text: rest, value } = withoutLine(text, PRINTER);
  const ok = value && typeof value === 'object' && typeof value.printer === 'string' && value.settings && typeof value.settings === 'object';
  return { text: rest, printer: ok ? value : null };
}

/**
 * The JSON on a file's `#~ …` line, and the text without the line. An unreadable line gives
 * nothing, and goes too.
 * @param {string} text
 * @param {string} prefix
 */
function withoutLine(text, prefix) {
  /** @type {any} */
  let value = null;
  const lines = text.split('\n').filter((l) => {
    if (!l.startsWith(prefix)) return true;
    try {
      value = JSON.parse(l.slice(prefix.length));
    } catch {
      // An unreadable line: nothing from it.
    }
    return false;
  });
  return { text: lines.join('\n').replace(/^\n+/, ''), value };
}

/**
 * A link that opens a project (the claude.ai connector's "Open in EasyCAD"): `#open=<the file,
 * deflate-raw, base64url>` or `#load=<an https address ending /f/<id>>`, and `&name=<its name>`.
 * Anything else: null.
 * @param {string} hash location.hash
 * @returns {{ open?: Uint8Array, load?: string, name: string } | null}
 */
export function projectLink(hash) {
  const q = new URLSearchParams(String(hash || '').replace(/^#/, ''));
  const name = (q.get('name') || '').slice(0, 80);
  const load = q.get('load');
  if (load) {
    try {
      const u = new URL(load);
      return u.protocol === 'https:' && /^\/f\/[0-9a-f]{32}$/.test(u.pathname) && !u.search ? { load: u.href, name } : null;
    } catch {
      return null;
    }
  }
  const open = q.get('open');
  if (!open || !/^[A-Za-z0-9_-]+$/.test(open)) return null;
  const b = atob(open.replace(/-/g, '+').replace(/_/g, '/'));
  return { open: Uint8Array.from(b, (c) => c.charCodeAt(0)), name };
}

/**
 * A settings file (Settings, Save settings): the project's setting values, its colours, and its
 * printer settings (the Print tab's, and the export scale), as a project file's `#~ printer`
 * line holds them, without the recipe.
 * @param {{ project: string, printer: string, values: Record<string, unknown>, colors?: unknown, settings: Record<string, unknown>, scale?: number }} o
 */
export function settingsFile({ project, printer, values, colors, settings, scale = 1 }) {
  return {
    app: 'EasyCAD',
    kind: 'settings',
    version: 3,
    about:
      "The settings' values and the printer settings (Settings, Load settings puts them back into the open project). The recipe isn't in here: to change what the project does, or to have an AI change it, use the project file (Settings, Save), which holds the recipe and these settings together.",
    project,
    printer,
    printerSettings: scale !== 1 ? { printer, settings, scale } : { printer, settings },
    values,
    ...(colors ? { colors } : {}),
  };
}

/**
 * The printer settings a settings file holds (as `withoutPrinter` gives a project file's), or
 * null (a file from before 15 Dec 2026 has none).
 * @param {any} data
 * @returns {{ printer: string, settings: Record<string, unknown>, scale?: number } | null}
 */
export function settingsFilePrinter(data) {
  const p = data?.printerSettings;
  return p && typeof p === 'object' && typeof p.printer === 'string' && p.settings && typeof p.settings === 'object' ? p : null;
}
