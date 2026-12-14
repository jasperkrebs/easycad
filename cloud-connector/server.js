// The claude.ai connector's server: MCP over HTTP (JSON answers, no sessions), the tools, and
// the projects kept between calls. No browser and no graphics card: the engine runs here (its
// WebAssembly), pictures are drawn in software (picture.js), and "Open in EasyCAD" links carry
// a project to the app on any device. worker.js wires it to Cloudflare; tests run it in Node.
// docs/agents.md.

import { applyEdits, numbered, runStatus } from '../web/js/agent.js';
import { LANGUAGE_GUIDE } from '../web/js/language-guide.js';
import { PRINTERS, applyMaterial, changeSettings, isRobot, machineGuide, newProfile, printerFor, profileFrom, scaleRatio, settingsOf } from '../web/js/print.js';
import { checkInput, formatIssue, newId as newRequestId, newIssueUrl, statusOf } from '../web/js/requests.js';
import { checkValues } from '../web/js/settings.js';
import { batchPlanLine, colorsLine, fileNote, parseTemplateIndex, printerLine, withoutBatch, withoutColors, withoutFileNote, withoutPrinter } from '../web/js/templates.js';
import { PALETTE, VIEWS, base64, png, sheet } from './picture.js';

export const SERVER_VERSION = '1.0.0';

/**
 * @typedef {object} Engine the WebAssembly engine's functions (web/pkg/easycad_wasm.js)
 * @property {(source: string, values: any, quality: string, simulate?: number, wall?: boolean) => any} evaluate
 * @property {(source: string, values: any, which: string, profile: any) => { name: string, data: Uint8Array }} exportFile
 * @property {(source: string, name: string) => string} setPrinter
 * @property {() => string} nodeCatalog
 */

/**
 * @typedef {object} Store the projects, by name: their file text
 * @property {() => Promise<{ name: string, updated: number }[]>} list
 * @property {(name: string) => Promise<string | null>} get
 * @property {(name: string, text: string) => Promise<void>} put
 * @property {(name: string) => Promise<void>} remove
 * @property {(text: string) => Promise<string>} [share] keeps a copy for a link; its id
 * @property {(name: string, data: Uint8Array) => Promise<string>} [keepFile] keeps a file to download; its id
 */

/** A file name's safe form. */
const slug = (s) => String(s).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'project';

/** A project's name: letters, digits, spaces, - _ . (as a file would be called). */
export function projectName(raw) {
  const s = String(raw ?? '')
    .replace(/\.easycad$/i, '')
    .trim();
  if (!/^[\p{L}\p{N} _.()-]{1,80}$/u.test(s)) throw new Error(`"${raw}" isn't a project name (letters, digits, spaces, - _ . ( ); 80 at most)`);
  return s;
}

/**
 * A project file split: its recipe, and its `#~` lines' data (printer, colours, batch plan).
 * @param {string} text
 */
export function splitFile(text) {
  const { text: a, colors } = withoutColors(withoutFileNote(text));
  const { text: b, plan } = withoutBatch(a);
  const { text: recipe, printer } = withoutPrinter(b);
  return { recipe, colors, printer, plan };
}

/**
 * A project file again (as the app's Save writes it).
 * @param {{ recipe: string, colors: any, printer: any, plan: any }} f
 * @param {string} site
 * @param {{ plan?: boolean }} [o] the batch plan in or out (out for links: it can be long)
 */
export function joinFile(f, site, o = {}) {
  const lines = [fileNote(site), ''];
  if (f.printer) lines.push(printerLine(f.printer.printer, f.printer.settings, f.printer.scale ?? 1));
  if (f.colors) lines.push(colorsLine(f.colors));
  if (f.plan && o.plan !== false) lines.push(batchPlanLine(f.plan));
  return `${lines.join('\n')}\n\n${f.recipe.replace(/^\n+/, '')}`;
}

/** Text to deflate-raw, base64url (the app's `#open=` link). */
export async function packLink(text) {
  const bytes = new Uint8Array(await new Response(new Blob([new TextEncoder().encode(text)]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer());
  return base64(bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/**
 * The server: `handle(message)` answers one JSON-RPC message.
 * `origin` is the server's own address, for short links (`<origin>/f/<id>`, the app fetches it).
 * `renderer` (on a computer with a graphics card: renderer.mjs) adds renders; `requests` says
 * where feature requests go (the AI proxy files them; without it, a prefilled GitHub page).
 * @param {{ engine: Engine, store: Store, site: string, origin?: string, renderer?: any, requests?: { proxy?: string, password?: string, repo?: string }, fetchText?: (url: string) => Promise<string> }} o
 */
export function createServer({ engine, store, site, origin = '', renderer = null, requests = {}, fetchText = defaultFetch }) {
  const app = new URL('.', site).href;
  /** The app's template list (it changes from the app, so read each time). */
  const templates = async () => parseTemplateIndex(await fetchText(new URL('templates/index.json', app).href));

  /** Runs a project file, with settings' values written in first. */
  const run = (text, values = {}, quality = 'preview') => engine.evaluate(text, values, quality, undefined, false);

  /** The project's printer (the recipe's `printer` line) and its settings (the file's `#~ printer`). */
  const printerOf = (text, r) => {
    const id = printerFor(r.printer || '') || 'p1p';
    const saved = splitFile(text).printer;
    const profile = saved && saved.printer === id ? profileFrom(id, saved.settings) : newProfile(id);
    // The scale the print is saved at (the Export field's), whichever printer.
    const scale = typeof saved?.scale === 'number' && saved.scale >= 0.01 && saved.scale <= 100 ? saved.scale : 1;
    return { id, profile: scale === 1 ? profile : { ...profile, scale }, scale };
  };

  const errorsOf = (r) => r.diagnostics.filter((d) => d.severity === 'error').map((d) => `line ${d.line}: ${d.message}`);

  /** A run, short: no steps (read_recipe has them), no settings (list_settings has them). */
  const ranText = (r, notes = []) => {
    const lines = runStatus(r).split('\n');
    const keep = lines.filter((l, i) => !l.startsWith('Settings: ') && l !== 'Steps:' && !(l.startsWith('  ') && lines.slice(0, i).includes('Steps:') && !/ (error|warning): /.test(l)));
    return [notes.length ? `Notes: ${notes.join('; ')}` : '', `Parts: ${(r.prints || []).map((p) => p.name).join(', ') || 'none'}`, ...keep].filter(Boolean).join('\n');
  };

  async function load(name) {
    const n = projectName(name);
    const text = await store.get(n);
    if (text === null) {
      const all = (await store.list()).map((p) => p.name);
      throw new Error(`No project "${n}". Projects: ${all.join(', ') || 'none yet (new_project or import_project)'}`);
    }
    return { name: n, text };
  }

  /** Saves a project's text after a run, refusing nothing (a broken recipe is kept, as in the app). */
  const save = (name, text) => store.put(name, text);

  /** The parts' colours for pictures: the file's own, else the palette by part. */
  const colorsFor = (text, r) => {
    const { colors } = splitFile(text);
    return (r.prints || []).map((p, i) => colors?.parts?.[p.name]?.color || PALETTE[i % PALETTE.length]);
  };
  const shapeOf = (text, r) => ({ positions: r.mesh.positions, indices: r.mesh.indices, partRuns: r.parts?.mesh || [], colors: colorsFor(text, r) });

  /** A view from a name or angles. */
  const viewOf = (a, fallback = 'three-quarter') => {
    if (a.azimuth !== undefined || a.elevation !== undefined) return { azimuth: Number(a.azimuth) || 0, elevation: Number(a.elevation ?? 20), cut: Boolean(a.cut), label: a.label || '' };
    const v = VIEWS[a.view || fallback];
    if (!v) throw new Error(`No view "${a.view}". Views: ${Object.keys(VIEWS).join(', ')}`);
    return { ...v, cut: v.cut || Boolean(a.cut) };
  };

  const picture = async (cells, o) => {
    const s = sheet(cells, o);
    return { type: 'image', data: base64(await png(s.img, s.w, s.h)), mimeType: 'image/png' };
  };
  const text = (t) => ({ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t, null, 2) });
  const obj = (properties, required = []) => ({ type: 'object', properties, required, additionalProperties: false });
  const fileTools = (name, r, id) => {
    const prints = r.prints || [];
    const base = slug(name);
    const out = prints.map((part, i) => ({ which: i ? `print:${i}` : 'print', file: `${base}${prints.length > 1 ? `-${slug(part.name)}` : ''}${isRobot(id) ? '.zip' : '.gcode'}`, what: `${isRobot(id) ? 'robot program' : 'G-code'} for the ${PRINTERS[id].name}: ${part.name}` }));
    (r.exports || []).forEach((x, i) => out.push({ which: String(i), file: x.file, what: 'export' }));
    return out;
  };

  const P = { project: { type: 'string', description: 'The project’s name (list_projects).' } };
  const viewProps = {
    view: { type: 'string', enum: Object.keys(VIEWS), description: 'three-quarter, front, cut (the front cut through the axis: what’s inside), side, top, below.' },
    azimuth: { type: 'number', description: 'Degrees round from the front (instead of view).' },
    elevation: { type: 'number', description: 'Degrees up (negative: from below).' },
    cut: { type: 'boolean', description: 'Cut away the near half.' },
  };

  /** @type {{ name: string, description: string, inputSchema: any, run: (a: any) => Promise<any> }[]} */
  const tools = [
    {
      name: 'easycad_guide',
      description: 'How to sketch and prototype with EasyCAD here: the workflow, lamp settings, pictures, links to the app. Read it once before a bigger task.',
      inputSchema: obj({}),
      run: async () => ({ content: [text(GUIDE)] }),
    },
    {
      name: 'language_reference',
      description:
        'The EasyCAD recipe language and every step it has (generated from the engine), and the pellet printer: read it before writing or changing a recipe (write_recipe, edit_recipe, new_project with a recipe). Long: read it once per conversation.',
      inputSchema: obj({}),
      run: async () => ({ content: [text(`${LANGUAGE_GUIDE}\n\n${machineGuide()}\n\nThe steps a recipe can use (inputs with = have defaults):\n\n${engine.nodeCatalog().trim()}`)] }),
    },
    {
      name: 'set_printer',
      description: `The project's printer (${Object.entries(PRINTERS).map(([id, p]) => `${id}: ${p.name}`).join('; ')}), and its machine settings by key (temperatures, nozzle, travel speed, centre, rotation…; none: as they are) or a material preset (the G1's). Kept in the project, as the app's Print tab keeps them. Without arguments: the current printer and its settings.`,
      inputSchema: obj(
        {
          ...P,
          printer: { type: 'string', enum: Object.keys(PRINTERS) },
          settings: { type: 'object', additionalProperties: true },
          material: { type: 'string' },
          scale: { type: 'number', description: 'The print saved scaled 1:N, as N (10 for 1:10: positions, line widths and layer heights; flow at most the printer’s max flow; 1 as designed). For a test print of a pellet project on the P1P: the scale, and printer p1p.' },
        },
        ['project'],
      ),
      run: async (a) => {
        const p = await load(a.project);
        let file = p.text;
        let { id, profile, scale } = printerOf(file, run(file));
        const notes = [];
        if (a.scale !== undefined) {
          const n = Number(a.scale);
          if (Number.isFinite(n) && n >= 0.01 && n <= 100) scale = n >= 1 ? 1 / n : n;
          else notes.push('`scale` is N for 1:N, from 0.01 to 100');
        }
        if (a.printer && a.printer !== id) {
          if (!PRINTERS[a.printer]) throw new Error(`No printer "${a.printer}". Printers: ${Object.keys(PRINTERS).join(', ')}`);
          const f = splitFile(file);
          f.recipe = engine.setPrinter(f.recipe, PRINTERS[a.printer].name);
          id = a.printer;
          profile = newProfile(id);
          file = joinFile(f, app);
        }
        if (a.material) notes.push(...applyMaterial(id, profile, a.material).notes);
        if (a.settings) notes.push(...changeSettings(id, profile, a.settings).notes);
        const f = splitFile(file);
        f.printer = { printer: id, settings: settingsOf(id, profile), ...(scale !== 1 ? { scale } : {}) };
        const r = run(joinFile(f, app));
        await save(p.name, r.source);
        const settings = Object.entries(settingsOf(id, profile)).map(([k, v]) => `${k} = ${JSON.stringify(v)}`).join('\n');
        return { content: [text(`${PRINTERS[id].name} (${id}), saved ${scale === 1 ? 'as designed' : `scaled ${scaleRatio(scale)}`}.${notes.length ? `\nNotes: ${notes.join('; ')}` : ''}\n${ranText(r)}\nMachine settings:\n${settings}`)] };
      },
    },
    {
      name: 'export_gcode',
      description:
        "Makes the project's G-code with EasyCAD's own G-code writer (start and end blocks, extrusion, the printer's checks), for its printer and machine settings: per part, or one of the recipe's other files (`which` from the list given without it). Gives a download link (kept 30 days), the size and the G-code's first lines; refuses, with the reason, a toolpath that isn't safe to print. Never write G-code yourself: make the recipe and export it here.",
      inputSchema: obj({ ...P, which: { type: 'string', description: "'print' (the first part), 'print:1'…, or an export's number; omit to list them." }, lines: { type: 'number', description: 'How many first lines to show (default 40, at most 400).' } }, ['project']),
      run: async (a) => {
        const p = await load(a.project);
        const r = run(p.text, {}, 'final');
        const errs = errorsOf(r);
        if (errs.length) return { content: [text(`Fix the recipe first:\n${errs.join('\n')}`)], isError: true };
        const { id, profile } = printerOf(p.text, r);
        const files = fileTools(p.name, r, id);
        if (a.which === undefined) return { content: [text(files.length ? files.map((f) => `${f.which}: ${f.file} (${f.what})`).join('\n') : 'Nothing to export: the recipe prints nothing.')] };
        const entry = files.find((f) => f.which === String(a.which));
        if (!entry) return { content: [text(`No file "${a.which}". Files:\n${files.map((f) => `${f.which}: ${f.file}`).join('\n')}`)], isError: true };
        const made = engine.exportFile(p.text, {}, entry.which, profile);
        const name = made.name || entry.file;
        const isText = /\.(gcode|txt|svg|obj|stl|step|csv|json)$/i.test(name) && !/\.gcode\.3mf$/i.test(name);
        const body = isText ? new TextDecoder().decode(made.data) : '';
        const head = isText ? body.split('\n').slice(0, Math.min(400, Math.max(0, Number(a.lines ?? 40)))).join('\n') : '';
        const link = store.keepFile && origin ? `${origin}/d/${await store.keepFile(name, made.data)}/${encodeURIComponent(name)}` : '';
        const summary = [`${name}: ${made.data.length.toLocaleString('en')} bytes${isText ? `, ${body.split('\n').length.toLocaleString('en')} lines` : ''}, for the ${PRINTERS[id].name}.`, link ? `Download (30 days): ${link}` : 'No download link here: ask for the file as text (`lines`), or open_in_app and export there.'];
        const part = (r.prints || [])[entry.which.startsWith('print') ? Number(entry.which.split(':')[1] || 0) : -1];
        if (part) summary.push(ranText({ ...r, prints: [part] }).split('\n').filter((l) => l.startsWith('Prints')).join('\n'));
        return { content: [text(summary.filter(Boolean).join('\n')), ...(head ? [text(head)] : [])] };
      },
    },
    {
      name: 'request_feature',
      description:
        "Asks for a new step (or a new input on a step) when no combination of the language's steps can make what the user wants (language_reference: fields, lists and maths cover a lot). Ask the user first, in the chat, and file only once they agree (`agreed`). A Claude Code session then builds it as a general, reusable step, tests it and ships it to the app and this connector (usually within an hour), or answers how to do it with the existing steps; feature_requests shows where it is. Describe the general capability, not the user's project.",
      inputSchema: obj(
        {
          title: { type: 'string', description: 'The capability in a few words, e.g. "Text outlines from a font".' },
          wanted: { type: 'string', description: "What the user asked for, in their words, and what it's for." },
          missing: { type: 'string', description: "Why the existing steps can't do it: what you tried or ruled out." },
          proposal: { type: 'string', description: 'The step: its name, inputs (with units and defaults), output, and exactly what it does. General enough to reuse.' },
          example: { type: 'string', description: 'A short recipe using the proposed step (optional).' },
          agreed: { type: 'boolean', description: 'The user said yes to filing it.' },
        },
        ['title', 'wanted', 'missing', 'proposal', 'agreed'],
      ),
      run: async (a) => {
        if (a.agreed !== true) return { content: [text('Not filed: ask the user first, then file it with `agreed: true`.')], isError: true };
        const bad = checkInput(a);
        if (bad) return { content: [text(bad)], isError: true };
        const issue = formatIssue(a, newRequestId());
        issue.body = issue.body.replace("Filed by EasyCAD's in-app agent", "Filed through EasyCAD's claude.ai connector");
        const repo = requests.repo || 'jasperkrebs/easycad';
        const page = () => ({ content: [text(`Not filed automatically (${why}). The user can file it with one tap: ${newIssueUrl(repo, issue)}`)] });
        let why = 'no AI proxy set up for this connector';
        if (requests.proxy && requests.password) {
          try {
            const r = await fetch(new URL('/feature-request', requests.proxy), { method: 'POST', headers: { authorization: `Bearer ${requests.password}`, 'content-type': 'application/json' }, body: JSON.stringify(issue) });
            const got = await r.json().catch(() => ({}));
            if (r.ok) return { content: [text(`${got.duplicate ? 'Already asked for' : 'Filed'}: ${got.url} (#${got.number}). It's usually built within an hour; feature_requests shows where it is.`)] };
            why = got?.error?.message || `the proxy answered ${r.status}`;
          } catch (err) {
            why = `the proxy couldn't be reached: ${err.message || err}`;
          }
        }
        return page();
      },
    },
    {
      name: 'feature_requests',
      description: "The feature requests filed for EasyCAD (from the app or here): each one's state (waiting, being built, shipped, answered) and link, newest first.",
      inputSchema: obj({}),
      run: async () => {
        const repo = requests.repo || 'jasperkrebs/easycad';
        const r = await fetch(`https://api.github.com/repos/${repo}/issues?labels=feature-request&state=all&per_page=20`, { headers: { accept: 'application/vnd.github+json', 'user-agent': 'easycad-connector' } });
        if (!r.ok) throw new Error(`GitHub answered ${r.status}`);
        const list = (await r.json()).filter((i) => !i.pull_request);
        return { content: [text(list.length ? list.map((i) => `#${i.number} ${i.title}: ${statusOf(i)} · ${i.html_url}`).join('\n') : 'No feature requests yet.')] };
      },
    },
    {
      name: 'list_projects',
      description: 'The projects kept here (each a .easycad file), newest first.',
      inputSchema: obj({}),
      run: async () => {
        const all = await store.list();
        return { content: [text(all.length ? all.map((p) => `${p.name} · ${new Date(p.updated).toISOString().slice(0, 16).replace('T', ' ')}`).join('\n') : 'No projects yet: new_project (from a template) or import_project (a .easycad file’s text).')] };
      },
    },
    {
      name: 'list_templates',
      description: 'The templates a new project can start from.',
      inputSchema: obj({}),
      run: async () => ({ content: [text((await templates()).map((t) => `${t.id}: ${t.name}`).join('\n'))] }),
    },
    {
      name: 'new_project',
      description: 'A new project under a name of its own: from a template (list_templates), or from a recipe you write (language_reference first): anything to print, not only what the templates make.',
      inputSchema: obj({ ...P, template: { type: 'string' }, recipe: { type: 'string', description: 'A whole recipe (starting `easycad 0.1`), instead of a template.' } }, ['project']),
      run: async (a) => {
        const name = projectName(a.project);
        if ((await store.get(name)) !== null) throw new Error(`"${name}" exists: another name, or delete_project first`);
        let file;
        if (a.recipe) {
          if (!/^\s*(#.*\n\s*)*easycad\s+0\.\d/.test(a.recipe)) throw new Error('A recipe starts with `easycad 0.1` (language_reference)');
          file = joinFile({ recipe: a.recipe, colors: null, printer: null, plan: null }, app);
        } else {
          const list = await templates();
          if (!list.some((t) => t.id === a.template)) throw new Error(`A template (${list.map((t) => t.id).join(', ')}) or a recipe`);
          file = await fetchText(new URL(`templates/${a.template}.easycad`, app).href);
        }
        const r = run(file);
        await save(name, r.source);
        return { content: [text(`Made "${name}"${a.template ? ` from ${a.template}` : ''}.\n${ranText(r)}`)], isError: errorsOf(r).length > 0 };
      },
    },
    {
      name: 'import_project',
      description: "Keeps a .easycad file's text (one the user attached or pasted) as a project here.",
      inputSchema: obj({ ...P, text: { type: 'string', description: 'The whole .easycad file.' } }, ['project', 'text']),
      run: async (a) => {
        const name = projectName(a.project);
        if (!/^\s*(#|easycad\s)/m.test(a.text) || !/easycad\s+0\.\d/.test(a.text)) throw new Error("That isn't an EasyCAD project file (it has no `easycad 0.1` line).");
        const r = run(a.text);
        await save(name, r.source);
        return { content: [text(`Kept "${name}".\n${ranText(r)}`)] };
      },
    },
    {
      name: 'copy_project',
      description: 'Copies a project under a new name: a variant to change without losing the first.',
      inputSchema: obj({ from: { type: 'string' }, to: { type: 'string' } }, ['from', 'to']),
      run: async (a) => {
        const p = await load(a.from);
        await save(projectName(a.to), p.text);
        return { content: [text(`Copied "${p.name}" to "${projectName(a.to)}".`)] };
      },
    },
    {
      name: 'delete_project',
      description: 'Deletes a project kept here.',
      inputSchema: obj({ ...P }, ['project']),
      run: async (a) => {
        const p = await load(a.project);
        await store.remove(p.name);
        return { content: [text(`Deleted "${p.name}".`)] };
      },
    },
    {
      name: 'read_recipe',
      description: "A project's recipe with line numbers (without the file's #~ lines: printer, colours).",
      inputSchema: obj({ ...P }, ['project']),
      run: async (a) => ({ content: [text(numbered(splitFile((await load(a.project)).text).recipe))] }),
    },
    {
      name: 'edit_recipe',
      description: 'Changes the recipe by replacing exact text: each `old` copied exactly from read_recipe (once in it) becomes `new`. All or none; the recipe runs after.',
      inputSchema: obj({ ...P, edits: { type: 'array', minItems: 1, items: obj({ old: { type: 'string' }, new: { type: 'string' } }, ['old', 'new']) } }, ['project', 'edits']),
      run: async (a) => {
        const p = await load(a.project);
        const f = splitFile(p.text);
        const edited = applyEdits(f.recipe, a.edits);
        if (edited.error) return { content: [text(edited.error)], isError: true };
        const r = run(joinFile({ ...f, recipe: edited.text }, app));
        await save(p.name, r.source);
        return { content: [text(ranText(r))], isError: errorsOf(r).length > 0 };
      },
    },
    {
      name: 'write_recipe',
      description: 'Replaces the whole recipe (it starts with `easycad 0.1`), keeping the printer and colours; runs it.',
      inputSchema: obj({ ...P, recipe: { type: 'string' } }, ['project', 'recipe']),
      run: async (a) => {
        const p = await load(a.project);
        const r = run(joinFile({ ...splitFile(p.text), recipe: a.recipe }, app));
        await save(p.name, r.source);
        return { content: [text(ranText(r))], isError: errorsOf(r).length > 0 };
      },
    },
    {
      name: 'list_settings',
      description: "A project's settings: name = value unit (range) [choices] · label. A lamp has hundreds: `filter` keeps those whose name, label or group holds it (cone., opening, pattern…).",
      inputSchema: obj({ ...P, filter: { type: 'string' } }, ['project']),
      run: async (a) => {
        const r = run((await load(a.project)).text);
        const f = String(a.filter || '').toLowerCase();
        const all = r.params || [];
        const some = f ? all.filter((p) => `${p.name} ${p.label} ${p.group || ''}`.toLowerCase().includes(f)) : all;
        const line = (p) => `${p.name} = ${JSON.stringify(p.value)}${p.unit ? ` ${p.unit}` : ''}${p.min != null && p.max != null ? ` (${p.min}..${p.max})` : ''}${p.choices?.length ? ` [${p.choices.join(' | ')}]` : ''} · ${p.label}`;
        return { content: [text(`${some.length} of ${all.length} settings\n${some.map(line).join('\n')}`)] };
      },
    },
    {
      name: 'set_settings',
      description: 'Moves settings to new values, each in its own unit (as list_settings shows), clamped to their ranges; the recipe runs and the project keeps them. E.g. {"cone.opening": 285, "cone.shape": "bell"}.',
      inputSchema: obj({ ...P, values: { type: 'object', additionalProperties: true } }, ['project', 'values']),
      run: async (a) => {
        const p = await load(a.project);
        const { values, notes } = checkValues(run(p.text).params || [], a.values);
        if (!Object.keys(values).length) return { content: [text(`Nothing changed: ${notes.join('; ')}`)], isError: true };
        const r = run(p.text, values);
        await save(p.name, r.source);
        return { content: [text(ranText(r, notes))], isError: errorsOf(r).length > 0 };
      },
    },
    {
      name: 'set_colors',
      description: "Each part's colour (#rrggbb), as the pictures here and the app's custom colours show it, and its opacity (0.05–1) for the app. E.g. {\"cone\": \"#7c3c3c\"} or {\"cone\": {\"color\": \"#7c3c3c\", \"opacity\": 0.6}}.",
      inputSchema: obj({ ...P, parts: { type: 'object', additionalProperties: true } }, ['project', 'parts']),
      run: async (a) => {
        const p = await load(a.project);
        const f = splitFile(p.text);
        const names = (run(p.text).prints || []).map((x) => x.name);
        const colors = f.colors && typeof f.colors === 'object' ? { ...f.colors } : { light: 0.5, shadow: 0.5, hang: 'down', bulb: null };
        colors.parts = { ...(colors.parts || {}) };
        for (const [part, look] of Object.entries(a.parts)) {
          if (!names.includes(part)) throw new Error(`No part "${part}". Parts: ${names.join(', ')}`);
          const l = typeof look === 'string' ? { color: look } : look || {};
          if (!/^#[0-9a-f]{6}$/i.test(String(l.color ?? colors.parts[part]?.color))) throw new Error(`A colour is #rrggbb, not "${l.color}"`);
          colors.parts[part] = { ...colors.parts[part], ...l, opacity: Math.min(1, Math.max(0.05, Number(l.opacity ?? colors.parts[part]?.opacity ?? 1))) };
        }
        colors.custom = true;
        await save(p.name, joinFile({ ...f, colors }, app));
        return { content: [text(`Colours: ${JSON.stringify(colors.parts)}`)] };
      },
    },
    {
      name: 'look',
      description: 'Pictures of a project (no render: shaded drawings, each part in its colour): by default the 3/4 view, the front, the front cut through the axis (the shades inside each other) and the top; or one view (view, or azimuth/elevation).',
      inputSchema: obj({ ...P, ...viewProps, size: { type: 'number', description: 'Each picture’s side, px (default 360).' } }, ['project']),
      run: async (a) => {
        const p = await load(a.project);
        const r = run(p.text);
        const shape = shapeOf(p.text, r);
        const errs = errorsOf(r);
        if (!r.mesh.positions.length) return { content: [text(`Nothing to draw.${errs.length ? ` Errors:\n${errs.join('\n')}` : ''}`)], isError: true };
        const one = a.view || a.azimuth !== undefined || a.elevation !== undefined;
        const cells = one ? [{ shape, view: viewOf(a), label: `${p.name} ${viewOf(a).label || ''}` }] : ['three-quarter', 'front', 'cut', 'top'].map((v) => ({ shape, view: VIEWS[v], label: VIEWS[v].label }));
        return { content: [await picture(cells, { columns: one ? 1 : 2, cell: a.size || (one ? 560 : 360) }), ...(errs.length ? [text(`Errors:\n${errs.join('\n')}`)] : [])] };
      },
    },
    {
      name: 'compare',
      description:
        "Variants side by side in one labelled picture, drawn to one scale: either other projects (`projects`), or `variants` of this project, each { label, values (settings), colors } on top of it (not kept: copy_project and set_settings keep one). Up to 16.",
      inputSchema: obj({
        ...P,
        projects: { type: 'array', items: { type: 'string' }, description: 'Projects to compare (instead of variants).' },
        variants: { type: 'array', maxItems: 16, items: obj({ label: { type: 'string' }, values: { type: 'object', additionalProperties: true }, colors: { type: 'object', additionalProperties: true } }, ['label']) },
        ...viewProps,
        columns: { type: 'number' },
        size: { type: 'number', description: 'Each picture’s side, px (default 300).' },
      }),
      run: async (a) => {
        const view = viewOf(a);
        const cells = [];
        const notes = [];
        if (Array.isArray(a.projects) && a.projects.length) {
          for (const name of a.projects.slice(0, 16)) {
            const p = await load(name);
            const r = run(p.text);
            cells.push({ shape: shapeOf(p.text, r), view, label: p.name });
          }
        } else {
          if (!a.project || !Array.isArray(a.variants) || !a.variants.length) throw new Error('compare needs `projects`, or a `project` and its `variants`');
          const p = await load(a.project);
          const params = run(p.text).params || [];
          for (const v of a.variants.slice(0, 16)) {
            const { values, notes: n } = checkValues(params, v.values || {});
            const r = run(p.text, values);
            const shape = shapeOf(p.text, r);
            (r.prints || []).forEach((part, i) => {
              const c = v.colors?.[part.name];
              if (c) shape.colors[i] = typeof c === 'string' ? c : c.color;
            });
            const errs = errorsOf(r);
            if (n.length || errs.length) notes.push(`${v.label}: ${[...n, ...errs].join('; ')}`);
            cells.push({ shape, view, label: v.label });
          }
        }
        return { content: [await picture(cells, { columns: a.columns, cell: a.size || 300 }), ...(notes.length ? [text(`Notes:\n${notes.join('\n')}`)] : [])] };
      },
    },
    {
      name: 'summary',
      description: "A project's run: errors and warnings, its size, and per part how it prints (layers, height, extrusion, grams, minutes).",
      inputSchema: obj({ ...P }, ['project']),
      run: async (a) => {
        const p = await load(a.project);
        return { content: [text(ranText(run(p.text, {}, 'final')))] };
      },
    },
    {
      name: 'open_in_app',
      description:
        "A link that opens the project in the EasyCAD app (phone or computer) with its settings, printer and colours: to see it in 3D, tune it by hand, render it, or export G-code there. Also the .easycad file's text, when asked (`file`).",
      inputSchema: obj({ ...P, file: { type: 'boolean', description: 'Also give the whole .easycad file.' } }, ['project']),
      run: async (a) => {
        const p = await load(a.project);
        const f = splitFile(p.text);
        const file = joinFile(f, app, { plan: false });
        const at = store.share && origin ? `load=${encodeURIComponent(`${origin}/f/${await store.share(file)}`)}` : `open=${await packLink(file)}`;
        const link = `${app}#${at}&name=${encodeURIComponent(p.name)}`;
        return { content: [text(`Open "${p.name}" in EasyCAD: ${link}`), ...(a.file ? [text(joinFile(f, app))] : [])] };
      },
    },
  ];

  // Renders, on a computer with a graphics card (node.mjs with renderer.mjs).
  const linkOf = (f) => `${origin}/d/${f.id}/${encodeURIComponent(f.name)}`;
  const jobReport = async (job) => {
    const secs = (t) => Math.round((Date.now() - t) / 1000);
    if (job.state === 'queued') return { content: [text(`Render ${job.id} (${job.project}) is waiting: number ${renderer.position(job)} in the queue. render_status waits for it.`)] };
    if (job.state === 'running') {
      const p = await renderer.progress();
      const at = p && p.target ? `${p.samples ?? 0} / ${p.target} samples` : p?.state || 'starting';
      return { content: [text(`Render ${job.id} (${job.project}) is under way: ${at}, ${secs(job.started)} s so far. It finishes and keeps its pictures whether or not anyone asks; render_status waits for it.`)] };
    }
    if (job.state === 'failed') return { content: [text(`Render ${job.id} failed: ${job.error}`)], isError: true };
    const files = job.files.map((f) => `${f.name}: ${linkOf(f)}`).join('\n');
    return { content: [text(`${job.note}\nDownloads (30 days):\n${files}`), ...(job.small ? [{ type: 'image', data: job.small.slice(job.small.indexOf(',') + 1), mimeType: 'image/jpeg' }] : [])] };
  };
  if (renderer) {
    tools.push(
      {
        name: 'render',
        description:
          "Renders a project (path-traced, on the EasyCAD computer's graphics card, as the app's Render tab) with its colours, plastics and bulb, and keeps the picture, the denoised picture and the project file it was made from, for download. Renders wait in a queue, one at a time; a final one takes minutes. Returns when it's done or after `wait_seconds` (default 40) with its progress; it goes on anyway: render_status waits for it and gives the picture. Camera: azimuth/elevation/zoom, else the lamp fitted from the front.",
        inputSchema: obj(
          {
            ...P,
            quality: { type: 'string', enum: ['final', 'preview'], description: 'final: the full size and samples; preview: quick (a few seconds to a minute).' },
            size: { type: 'number', description: "The picture's longer side in px." },
            samples: { type: 'number', description: 'Samples per pixel (more: less noise, longer).' },
            aspect: { type: 'number', description: 'Width / height (default 4:3 = 1.333).' },
            azimuth: { type: 'number', description: 'Degrees round: 0 the front, 90 its right side.' },
            elevation: { type: 'number', description: 'Degrees up: 20 from a little above, -15 from a little below.' },
            zoom: { type: 'number', description: '1 fits the lamp; above 1 comes closer.' },
            light: { type: 'boolean', description: 'The bulb on or off.' },
            apart: { type: 'number', description: 'A lamp taken apart: 0 together, 1 fully apart (light off unless `light`).' },
            settings: { type: 'object', additionalProperties: true, description: "The Render tab's other settings, e.g. { wall: { on: true, distance: 450 }, floor: {…}, lumens: 806, denoise: true }." },
            denoise: { type: 'boolean', description: 'Also the denoised picture (default true).' },
            wait_seconds: { type: 'number' },
          },
          ['project'],
        ),
        run: async (a) => {
          const p = await load(a.project);
          const { project: _, wait_seconds, ...options } = a;
          const job = renderer.start({ project: p.name, text: p.text, options });
          await renderer.wait(job, Math.max(0, Number(wait_seconds ?? 40)) * 1000);
          return jobReport(job);
        },
      },
      {
        name: 'render_status',
        description: 'Waits for a render (by its id; default the newest) up to `wait_seconds` (default 50) and gives its picture and downloads, or its progress.',
        inputSchema: obj({ id: { type: 'string' }, wait_seconds: { type: 'number' } }),
        run: async (a) => {
          const job = renderer.job(a.id);
          if (!job) return { content: [text(a.id ? `No render ${a.id}.` : 'No render has been started.')] };
          await renderer.wait(job, Math.max(0, Number(a.wait_seconds ?? 50)) * 1000);
          return jobReport(job);
        },
      },
      {
        name: 'stop_render',
        description: 'Stops a render (by id; default the newest): a waiting one never starts, a running one stops and keeps its picture so far.',
        inputSchema: obj({ id: { type: 'string' } }),
        run: async (a) => {
          const job = renderer.job(a.id);
          if (!job) return { content: [text('No render to stop.')] };
          await renderer.stop(job);
          return { content: [text(`Stopping ${job.id} (${job.project}).`)] };
        },
      },
    );
  }

  /** One JSON-RPC message's answer (null for a notification). */
  async function handle(msg) {
    const { id, method, params } = msg || {};
    if (id === undefined || id === null) return null;
    const reply = (result) => ({ jsonrpc: '2.0', id, result });
    const fail = (code, message) => ({ jsonrpc: '2.0', id, error: { code, message } });
    if (method === 'initialize') {
      return reply({
        protocolVersion: params?.protocolVersion || '2025-06-18',
        capabilities: { tools: {} },
        serverInfo: { name: 'easycad', title: 'EasyCAD', version: SERVER_VERSION },
        instructions: renderer ? INSTRUCTIONS.replace(/- No path-traced renders here[^\n]*/, '- Renders: render (path-traced on the EasyCAD computer, queued; render_status for the picture and downloads).') : INSTRUCTIONS,
      });
    }
    if (method === 'ping') return reply({});
    if (method === 'tools/list') return reply({ tools: tools.map(({ name, description, inputSchema }) => ({ name, description, inputSchema })) });
    if (method === 'tools/call') {
      const tool = tools.find((t) => t.name === params?.name);
      if (!tool) return fail(-32602, `No tool ${params?.name}`);
      try {
        return reply(await tool.run(params.arguments || {}));
      } catch (err) {
        return reply({ content: [text(String(err?.message || err))], isError: true });
      }
    }
    if (method === 'resources/list') return reply({ resources: [] });
    if (method === 'prompts/list') return reply({ prompts: [] });
    return fail(-32601, `No method ${method}`);
  }

  return { handle, tools };
}

async function defaultFetch(url) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`couldn't fetch ${url} (${r.status})`);
  return r.text();
}

export const INSTRUCTIONS = `EasyCAD: a parametric modeller for 3D-printed lamps, vases and other custom-toolpath prints. These tools keep projects (.easycad files) on the user's EasyCAD server and run the real engine on them: for sketching and prototyping together, from a phone or anywhere.
- Projects: list_projects; new_project (a template) or import_project (a file's text); copy_project for a variant to keep.
- Change: set_settings (find names with list_settings and a filter), set_colors, or the recipe (read_recipe, edit_recipe).
- See: look (shaded drawings: 3/4, front, cut, top); compare (variants or projects side by side, one scale).
- G-code: export_gcode (EasyCAD's own writer, its printer's checks, a download link). For anything to print, even something no template makes, write a recipe (language_reference) and export it: never write G-code by hand.
- open_in_app gives a link that opens the project in the EasyCAD app (3D, tuning by hand, renders).
- No path-traced renders here: those run in the app, or through the desktop connector on a computer.
- Missing a step the language doesn't have: request_feature (after the user agrees); feature_requests shows where requests are.
- easycad_guide has the whole workflow.`;

const GUIDE = `# Sketching with EasyCAD (the claude.ai connector)

EasyCAD projects are recipes (text) plus settings' values; the engine turns them into shapes,
toolpaths and G-code. These tools keep the user's projects on their EasyCAD server and run the
same engine as the app. There's no graphics card here: pictures are shaded drawings, not
renders; for a render, open_in_app (the app's Render tab) or the desktop connector.

## The loop
1. Pick or make a project: list_projects; new_project { project, template } (the Lamp: "lamp");
   import_project { project, text } with a .easycad file the user attached.
2. For each idea worth keeping, copy_project first (a variant), then change the copy:
   set_settings (list_settings with a filter finds names: "cone.", "opening", "pattern", "shape"),
   set_colors, or edit_recipe for what no setting does.
3. Look: look (3/4, front, cut, top; the cut shows the shades inside each other). Compare
   options with compare: { project, variants: [{ label, values }] } tries settings without
   keeping them; { projects: [...] } puts kept variants side by side. Same scale for all.
4. Read every answer's errors; a broken recipe is kept as it is, so fix or undo it.
5. G-code: set_printer (the printer and its machine settings), then export_gcode: EasyCAD's
   own G-code writer, with its checks, and a download link. Never write G-code by hand.
6. open_in_app for the user to see it in 3D, tune it by hand or render it.

## Something new (no template does it)
Read language_reference, then new_project { project, recipe }: a recipe of a few steps (a
shape, its toolpath, its print settings as params), e.g. a cylinder of 10 turns at layer 2 mm
and line 5 mm. Read the run's answer (errors, layers, height), look at it, set_printer, and
export_gcode. Make the numbers params, so the user can tune them in the app.

## Lamps
The Lamp's parts are shades named in its recipe (main, cone, …), each with settings under its
name: <part>.shape (cone, bell, dome, sphere, flat sphere, tube, in-out, own, log spiral),
<part>.opening (diameter, mm), <part>.length, <part>.fillet, <part>.end_straight and
<part>.end_len (a straight end), <part>.pattern_* (the woven pattern), <part>.direction,
<part>.mount (which port it screws on). Socket: socket (E27, E14), socket_turned (bulb up).
A robot-printed lamp has no overhang limit (90° is fine); on the printers, the summary's
warnings say what won't print.

## Good habits
- Name variants for what they are ("mosso-285-straight-end"), not "v2".
- Several options at once: one compare picture, not many looks.
- Say what changed and why in a sentence; show the picture.
- If no combination of steps can do what's asked (language_reference), say so and offer a
  feature request; file it with request_feature once the user agrees. Don't fake it.
- Renders (when this connector runs on the EasyCAD computer): render queues one, path-traced
  on its graphics card; preview first to check the framing, then final; render_status gives
  the picture and downloads.
`;
