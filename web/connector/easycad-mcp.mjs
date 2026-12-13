// EASYCAD-CONNECTOR: the EasyCAD connector, an MCP server for Claude (desktop app, Claude Code).
//
// It opens the live app (https://jasperkrebs.github.io/easycad/) in a browser of its own, out of
// sight (Chrome or Edge, headless, on this computer's graphics card), and hands its commands
// (`window.easycad`, web/js/api.js) to Claude as tools: open a project file from disk, change
// the recipe and its settings, export G-code, look at it, render it, and save the pictures and
// the project as rendered next to each other. No clicks, no dialogs, no downloads.
//
// No dependencies: Node 18 or newer (the Claude desktop app has its own), the browser over its
// DevTools pipe, MCP over stdio. The launcher in the desktop extension fetches this file from the
// site each time it starts, so every deploy of the app updates the connector too
// (docs/agents.md).

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** This file's version (the page's command set has its own, `easycad.version`). */
export const CONNECTOR_VERSION = '1.0.0';
/** The page's command set this connector needs, at least. */
const API_NEEDED = 1;

const SITE = process.env.EASYCAD_URL || 'https://jasperkrebs.github.io/easycad/';
const HOME = path.join(os.homedir(), '.easycad');
/** Where files go when a path isn't absolute: the last project's folder, else ~/EasyCAD. */
let folder = process.env.EASYCAD_FOLDER || path.join(os.homedir(), 'EasyCAD');

const log = (...a) => process.stderr.write(`[easycad] ${a.join(' ')}\n`);

// -------------------------------------------------------------------------------------------
// The browser: Chrome or Edge, headless, over the DevTools pipe
// -------------------------------------------------------------------------------------------

/** The browser to use: EASYCAD_BROWSER, else Chrome, Edge or Chromium where they usually are. */
export function findBrowser(env = process.env, platform = process.platform, exists = fs.existsSync) {
  if (env.EASYCAD_BROWSER) return env.EASYCAD_BROWSER;
  /** @type {string[]} */
  let candidates = [];
  if (platform === 'win32') {
    const roots = [env.PROGRAMFILES, env['PROGRAMFILES(X86)'], env.LOCALAPPDATA].filter(Boolean);
    for (const r of roots) candidates.push(path.win32.join(r, 'Google', 'Chrome', 'Application', 'chrome.exe'));
    for (const r of roots) candidates.push(path.win32.join(r, 'Microsoft', 'Edge', 'Application', 'msedge.exe'));
  } else if (platform === 'darwin') {
    candidates = [
      '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
      '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
      '/Applications/Chromium.app/Contents/MacOS/Chromium',
    ];
  } else {
    candidates = ['/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/microsoft-edge', '/usr/bin/chromium', '/usr/bin/chromium-browser', '/opt/pw-browsers/chromium'];
    // Playwright's Chromium (its folder holds the version): the first found.
    try {
      for (const d of fs.readdirSync('/opt/pw-browsers')) if (d.startsWith('chromium-')) candidates.push(`/opt/pw-browsers/${d}/chrome-linux/chrome`);
    } catch {
      // none
    }
  }
  return candidates.find((c) => exists(c)) || null;
}

/** The browser's flags: headless (unless EASYCAD_SHOW), never slowed down when out of sight. */
export function browserArgs(env = process.env) {
  return [
    ...(env.EASYCAD_SHOW === '1' ? [] : ['--headless=new']),
    '--remote-debugging-pipe',
    // Its own profile; EASYCAD_PROFILE for a second one (the Mac server's, next to this).
    `--user-data-dir=${env.EASYCAD_PROFILE || path.join(HOME, 'browser')}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--window-size=1400,1000',
    // A render goes on at full speed with no one looking.
    '--disable-background-timer-throttling',
    '--disable-renderer-backgrounding',
    '--disable-backgrounding-occluded-windows',
    '--disable-features=CalculateNativeWinOcclusion',
    // WebGL on the graphics card, or in software where there is none.
    '--ignore-gpu-blocklist',
    '--enable-unsafe-swiftshader',
    // Chrome won't start as root without this (servers, containers); never needed otherwise.
    ...(process.getuid?.() === 0 ? ['--no-sandbox'] : []),
    'about:blank',
  ];
}

/** The app in a headless browser, driven over its DevTools pipe (also the Mac server's renderer, cloud-connector/renderer.mjs). */
export class Browser {
  constructor() {
    this.proc = null;
    this.next = 1;
    /** @type {Map<number, { resolve: (v: any) => void, reject: (e: Error) => void }>} */
    this.waiting = new Map();
    this.session = '';
    this.starting = null;
    this.gpu = '';
  }

  /** The app's page, started when it isn't (the browser too). */
  ready() {
    if (this.session) return Promise.resolve();
    this.starting ||= this.start().catch((err) => {
      this.stop();
      throw err;
    });
    return this.starting;
  }

  async start() {
    const exe = findBrowser();
    if (!exe) throw new Error('No Chrome or Edge found. Install Google Chrome, or set EASYCAD_BROWSER to a Chromium-based browser.');
    fs.mkdirSync(HOME, { recursive: true });
    log('starting', exe);
    const proc = spawn(exe, browserArgs(), { stdio: ['ignore', 'ignore', 'pipe', 'pipe', 'pipe'] });
    this.proc = proc;
    let errText = '';
    proc.stderr?.on('data', (d) => (errText = (errText + d).slice(-2000)));
    proc.on('exit', (code) => {
      log('browser exited', String(code));
      for (const w of this.waiting.values()) w.reject(new Error(`the browser closed (${code})${errText ? `: ${errText.trim().split('\n').pop()}` : ''}`));
      this.waiting.clear();
      this.proc = null;
      this.session = '';
      this.starting = null;
    });
    proc.on('error', (err) => log('browser error', err.message));
    // A browser that dies closes its pipes: an error there is its exit, never this process's.
    for (const io of [proc.stdio[3], proc.stdio[4]]) /** @type {any} */ (io)?.on?.('error', (err) => log('browser pipe', err.message));
    const out = /** @type {import('node:stream').Readable} */ (proc.stdio[4]);
    let buf = '';
    out.setEncoding('utf8');
    out.on('data', (chunk) => {
      buf += chunk;
      let at;
      while ((at = buf.indexOf('\0')) >= 0) {
        const text = buf.slice(0, at);
        buf = buf.slice(at + 1);
        this.receive(text);
      }
    });
    const { targetId } = await this.send('Target.createTarget', { url: 'about:blank' });
    const { sessionId } = await this.send('Target.attachToTarget', { targetId, flatten: true });
    this.target = targetId;
    await this.send('Page.enable', {}, sessionId);
    await this.send('Runtime.enable', {}, sessionId);
    await this.send('Page.navigate', { url: SITE }, sessionId);
    this.session = sessionId;
    // The engine started and the command set there.
    const t0 = Date.now();
    for (;;) {
      const s = await this.eval('window.easycad ? window.easycad.status() : null').catch(() => null);
      if (s?.ready) {
        if ((s.api || 0) < API_NEEDED) throw new Error(`the app at ${SITE} is older than this connector (commands v${s.api}, needs v${API_NEEDED})`);
        break;
      }
      if (Date.now() - t0 > 120000) throw new Error(`the app at ${SITE} didn't start in 2 minutes`);
      await sleep(500);
    }
    this.gpu = await this.eval(`(() => { const gl = document.createElement('canvas').getContext('webgl2'); if (!gl) return 'no WebGL2'; const x = gl.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER); })()`).catch(() => '?');
    log('ready, graphics:', this.gpu);
  }

  receive(text) {
    let msg;
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    if (msg.id && this.waiting.has(msg.id)) {
      const w = /** @type {any} */ (this.waiting.get(msg.id));
      this.waiting.delete(msg.id);
      if (msg.error) w.reject(new Error(msg.error.message));
      else w.resolve(msg.result);
    } else if (msg.method === 'Inspector.targetCrashed' || (msg.method === 'Target.detachedFromTarget' && msg.params?.sessionId === this.session)) {
      log('the page went away:', msg.method);
      this.session = '';
      this.starting = null;
      for (const w of this.waiting.values()) w.reject(new Error('the app\'s page crashed (out of graphics memory?): it starts again with the next command'));
      this.waiting.clear();
    }
  }

  /** A DevTools command, its result. */
  send(method, params = {}, sessionId = undefined) {
    const pipe = /** @type {import('node:stream').Writable | undefined} */ (this.proc?.stdio[3]);
    if (!pipe) return Promise.reject(new Error('the browser is not running'));
    const id = this.next++;
    return new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject });
      pipe.write(`${JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) })}\0`);
    });
  }

  /** An expression in the page (awaited), its value. */
  async eval(expression) {
    const r = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, this.session);
    if (r.exceptionDetails) {
      const d = r.exceptionDetails;
      throw new Error(String(d.exception?.description || d.text || 'error').split('\n')[0].replace(/^Error: /, ''));
    }
    return r.result?.value;
  }

  /** One of the page's commands: `easycad.<name>(...args)`. */
  async call(name, ...args) {
    await this.ready();
    return this.eval(`window.easycad[${JSON.stringify(name)}](...${JSON.stringify(args)})`);
  }

  stop() {
    try {
      this.proc?.kill();
    } catch {
      // gone
    }
    this.proc = null;
    this.session = '';
    this.starting = null;
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// -------------------------------------------------------------------------------------------
// Files: paths from Claude, pictures and projects written
// -------------------------------------------------------------------------------------------

/** A path from Claude: `~` is home; relative ones are in the folder of the last project. */
export function resolvePath(p, base = folder) {
  const s = String(p || '').trim();
  if (!s) throw new Error('a path is needed');
  const home = s === '~' || s.startsWith('~/') || s.startsWith('~\\') ? path.join(os.homedir(), s.slice(1)) : s;
  return path.resolve(base, home);
}

function write(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, data);
  return file;
}

const fromDataUrl = (url) => Buffer.from(String(url).slice(String(url).indexOf(',') + 1), 'base64');

/** A name safe for a file. */
export const slug = (s) =>
  String(s || 'project')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '') || 'project';

/** Now as yyyymmdd-hhmm, for file names that sort. */
const stamp = (d = new Date()) => `${d.getFullYear()}${String(d.getMonth() + 1).padStart(2, '0')}${String(d.getDate()).padStart(2, '0')}-${String(d.getHours()).padStart(2, '0')}${String(d.getMinutes()).padStart(2, '0')}`;

/** A picture made small in the page (a JPEG data URL), to show in the chat. */
/** In the page: a picture (data URL) made at most `max` px, as a JPEG. */
export const SHRINK = `async (url, max) => { const img = new Image(); img.src = url; await img.decode(); const k = Math.min(1, max / Math.max(img.width, img.height)); const c = document.createElement('canvas'); c.width = Math.round(img.width * k); c.height = Math.round(img.height * k); const x = c.getContext('2d'); x.fillStyle = '#ffffff'; x.fillRect(0, 0, c.width, c.height); x.drawImage(img, 0, 0, c.width, c.height); return c.toDataURL('image/jpeg', 0.85); }`;

const image = (url) => ({ type: 'image', data: String(url).slice(String(url).indexOf(',') + 1), mimeType: String(url).slice(5, String(url).indexOf(';')) });
const text = (t) => ({ type: 'text', text: typeof t === 'string' ? t : JSON.stringify(t, null, 2) });

// -------------------------------------------------------------------------------------------
// Long jobs: a render or a sheet goes on after its call returns, and writes its own files
// -------------------------------------------------------------------------------------------

/** @type {{ kind: string, started: number, done: boolean, result: any, error: string, files: string[] } | null} */
let job = null;

async function startJob(kind, run, waitSeconds) {
  if (job && !job.done) throw new Error(`a ${job.kind} is under way: render_status waits for it, stop_render stops it`);
  const j = { kind, started: Date.now(), done: false, result: null, error: '', files: [] };
  job = j;
  const finished = run(j).then(
    (r) => {
      j.result = r;
      j.done = true;
    },
    (err) => {
      j.error = err.message || String(err);
      j.done = true;
    },
  );
  await Promise.race([finished, sleep(Math.max(0, Number(waitSeconds ?? 50)) * 1000)]);
  return jobReport(j);
}

async function jobReport(j) {
  if (!j.done) {
    const p = await browser.call('renderProgress').catch(() => null);
    const secs = Math.round((Date.now() - j.started) / 1000);
    const at = p && p.target ? `${p.samples ?? 0} / ${p.target} samples` : p?.state || 'starting';
    return { content: [text(`The ${j.kind} is under way (${at}, ${secs} s so far). Its files are written when it's done, whether or not anyone asks; render_status waits for it.`)] };
  }
  if (j.error) return { content: [text(`The ${j.kind} failed: ${j.error}`)], isError: true };
  return j.result;
}

// -------------------------------------------------------------------------------------------
// The tools
// -------------------------------------------------------------------------------------------

const browser = new Browser();
const call = (name, ...args) => browser.call(name, ...args);

/** A run's result as Claude reads it. */
const ranText = (r) => [r.ok ? 'Ran: no errors.' : `Errors:\n${(r.errors || []).join('\n')}`, r.notes?.length ? `Notes: ${r.notes.join('; ')}` : '', r.status || ''].filter(Boolean).join('\n');

const obj = (properties, required = []) => ({ type: 'object', properties, required, additionalProperties: false });
const cameraProps = {
  azimuth: { type: 'number', description: 'Degrees round the lamp: 0 the front, 90 its right side, 180 the back.' },
  elevation: { type: 'number', description: 'Degrees up: 0 level, 20 from a little above, -15 from a little below.' },
  zoom: { type: 'number', description: '1 fits the lamp; above 1 comes closer.' },
};

/** @type {{ name: string, description: string, inputSchema: any, run: (a: any) => Promise<any> }[]} */
export const TOOLS = [
  {
    name: 'easycad_status',
    description: "Starts EasyCAD (the live app, in a browser of the connector's own) if it isn't, and says what's open, the printer, the graphics card the renders use and the folder files go to.",
    inputSchema: obj({}),
    run: async () => {
      const s = await call('status');
      return { content: [text({ ...s, graphics: browser.gpu, folder, app: SITE, connector: CONNECTOR_VERSION })] };
    },
  },
  {
    name: 'easycad_guide',
    description: 'How to work with EasyCAD through these tools: the workflow, the settings that matter for lamps, rendering, files. Read it once before a bigger task.',
    inputSchema: obj({}),
    run: async () => {
      const r = await fetch(new URL('connector/SKILL.md', SITE));
      return { content: [text(r.ok ? await r.text() : `Couldn't fetch the guide (${r.status}).`)] };
    },
  },
  {
    name: 'open_project',
    description: 'Opens a project file (.easycad) from disk, with its printer settings, colours and render settings. Its folder becomes where files go (relative paths). Or `template` starts a new project from a template (list_templates).',
    inputSchema: obj({ path: { type: 'string', description: 'The .easycad file.' }, template: { type: 'string', description: 'A template id instead of a file.' } }),
    run: async (a) => {
      if (a.template) return { content: [text(ranText(await call('newProject', a.template)))] };
      const file = resolvePath(a.path);
      const r = await call('open', fs.readFileSync(file, 'utf8'), path.basename(file));
      folder = path.dirname(file);
      return { content: [text(`Opened ${file}.\n${ranText(r)}`)] };
    },
  },
  {
    name: 'list_templates',
    description: 'The templates a new project can start from.',
    inputSchema: obj({}),
    run: async () => ({ content: [text(await call('templates'))] }),
  },
  {
    name: 'save_project',
    description: "Saves the project as it is now (recipe, settings' values, printer, colours, render settings and camera) as a .easycad file. Save a variant under a new name to keep it.",
    inputSchema: obj({ path: { type: 'string', description: 'Where to save it (.easycad).' } }, ['path']),
    run: async (a) => {
      const file = resolvePath(a.path.endsWith('.easycad') ? a.path : `${a.path}.easycad`);
      write(file, await call('save'));
      return { content: [text(`Saved ${file}.`)] };
    },
  },
  {
    name: 'read_recipe',
    description: 'The recipe (the project as text), with line numbers.',
    inputSchema: obj({}),
    run: async () => ({ content: [text(await call('recipe', true))] }),
  },
  {
    name: 'edit_recipe',
    description: 'Changes the recipe by replacing exact text: each `old` copied exactly from the recipe (once in it) becomes `new`. All or none; the recipe runs after.',
    inputSchema: obj({ edits: { type: 'array', minItems: 1, items: obj({ old: { type: 'string' }, new: { type: 'string' } }, ['old', 'new']) } }, ['edits']),
    run: async (a) => {
      const r = await call('editRecipe', a.edits);
      return { content: [text(ranText(r))], isError: !r.ok };
    },
  },
  {
    name: 'write_recipe',
    description: 'Replaces the whole recipe (it starts with `easycad 0.1`) and runs it.',
    inputSchema: obj({ recipe: { type: 'string' } }, ['recipe']),
    run: async (a) => {
      const r = await call('writeRecipe', a.recipe);
      return { content: [text(ranText(r))], isError: !r.ok };
    },
  },
  {
    name: 'list_settings',
    description: "The settings window's settings: name = value unit (range), label. A lamp has hundreds: `filter` keeps those whose name, label or group holds it (e.g. 'cone.', 'opening', 'pattern').",
    inputSchema: obj({ filter: { type: 'string' } }),
    run: async (a) => {
      const all = await call('settings');
      const f = String(a.filter || '').toLowerCase();
      const some = f ? all.filter((p) => `${p.name} ${p.label} ${p.group || ''}`.toLowerCase().includes(f)) : all;
      const line = (p) =>
        `${p.name} = ${JSON.stringify(p.value)}${p.unit ? ` ${p.unit}` : ''}${p.min != null && p.max != null ? ` (${p.min}..${p.max})` : ''}${p.choices?.length ? ` [${p.choices.join(' | ')}]` : ''} · ${p.label}`;
      return { content: [text(`${some.length} of ${all.length} settings\n${some.map(line).join('\n')}`)] };
    },
  },
  {
    name: 'set_settings',
    description: "Moves settings to new values, each in its own unit (as list_settings shows), clamped to their ranges; the recipe runs after. E.g. {\"cone.opening\": 285, \"cone.shape\": \"bell\"}.",
    inputSchema: obj({ values: { type: 'object', additionalProperties: true } }, ['values']),
    run: async (a) => {
      const r = await call('set', a.values);
      return { content: [text(ranText(r))], isError: !r.ok };
    },
  },
  {
    name: 'set_printer',
    description: "The printer (p1p, g1, …), a material profile (the Ginger G1's) and machine settings by key, as the Print tab has them, and the scale the print is saved at (`scale`: N for 1:N, e.g. 10 for a test print of a pellet project on the P1P; 1 as designed). All optional; the printer's settings come back.",
    inputSchema: obj({ printer: { type: 'string' }, material: { type: 'string' }, settings: { type: 'object', additionalProperties: true }, scale: { type: 'number' } }),
    run: async (a) => {
      const r = await call('printer', a);
      return { content: [text(`${r.notes?.length ? `Notes: ${r.notes.join('; ')}\n` : ''}${r.printer}`)] };
    },
  },
  {
    name: 'export_files',
    description: "Writes the project's files: its G-code (one per part; the P1P's also as .gcode.3mf for Bambu Connect) and its exports. Without `which`, every one. Into `folder` (default: the project's).",
    inputSchema: obj({ which: { type: 'array', items: { type: 'string' }, description: "Some of them, by `which` (list them first with which: [])." }, folder: { type: 'string' } }),
    run: async (a) => {
      const files = await call('files');
      if (Array.isArray(a.which) && !a.which.length) return { content: [text(files)] };
      const dir = resolvePath(a.folder || '.');
      const wanted = Array.isArray(a.which) ? files.filter((f) => a.which.includes(f.which) || a.which.includes(f.name)) : files;
      if (!wanted.length) return { content: [text(`Nothing to write. Files: ${JSON.stringify(files)}`)], isError: true };
      const out = [];
      for (const f of wanted) {
        const got = await call('exportFile', f.which);
        out.push(write(path.join(dir, f.name || got.name), Buffer.from(got.base64, 'base64')));
      }
      return { content: [text(`Wrote:\n${out.join('\n')}`)] };
    },
  },
  {
    name: 'look',
    description: 'A quick picture of the 3D view (perspective, front, side, top) to check a shape: no render. `show`: shape, toolpath or both.',
    inputSchema: obj({ show: { type: 'string', enum: ['shape', 'toolpath', 'both'] } }),
    run: async (a) => ({ content: [image(await call('look', a.show || 'shape'))] }),
  },
  {
    name: 'set_looks',
    description: "The parts' looks for the 3D view and renders: per part a colour (#rrggbb), opacity (0.05–1) and material ({ plastic: pla | pla-matte | pla-silk | petg | petg-frosted | pc | pp | abs | tpu | wood | stone, … }); and the bulb. Without anything: the looks now, and the plastics and bulbs there are.",
    inputSchema: obj({ parts: { type: 'object', additionalProperties: true, description: '{ "cone": { "color": "#7c3c3c", "opacity": 0.6, "material": { "plastic": "pc" } } }' }, bulb: { type: ['string', 'null'] } }),
    run: async (a) => {
      for (const [part, look] of Object.entries(a.parts || {})) await call('setLook', part, look);
      if (a.bulb !== undefined) await call('setBulb', a.bulb);
      return { content: [text(await call('looks'))] };
    },
  },
  {
    name: 'render_settings',
    description: "The render's settings, changed by `update` (nested ones merged): light (bulb on), lumens, kelvin, room (light round it, 0–1), exposure (stops), bounces, preview/final { size (longer side, px), samples }, denoise, camera { view: front | three-quarter | side | below | above | top, lens (mm) }, wall/floor/ceiling { on, distance (mm) }, wall.from (axis | back), surface (#rrggbb), turn (upside down). Returns them all.",
    inputSchema: obj({ update: { type: 'object', additionalProperties: true } }),
    run: async (a) => ({ content: [text(a.update ? await call('setRender', a.update) : await call('renderSettings'))] }),
  },
  {
    name: 'set_assembly',
    description: 'How far the lamp is taken apart: 0 assembled, 1 exploded (a render of it then has the light off unless `light: true` is given to render).',
    inputSchema: obj({ amount: { type: 'number' } }, ['amount']),
    run: async (a) => ({ content: [text(`Taken apart: ${await call('assembly', a.amount)}`)] }),
  },
  {
    name: 'render',
    description:
      "Renders the project as it is (path-traced, on this computer's graphics card) and writes the picture, the denoised picture and the project file it was made from (to reopen exactly) next to each other. Returns when it's done, or after `wait_seconds` (default 50) with its progress: it goes on and writes its files anyway; render_status waits for it. Camera: azimuth/elevation/zoom, or `fit` for the view set in render_settings; neither: as the camera was left.",
    inputSchema: obj({
      out: { type: 'string', description: "The picture's path (.png); default <project>-render-<time>.png in the project's folder." },
      quality: { type: 'string', enum: ['final', 'preview'], description: "final: render_settings' final size and samples; preview: its preview ones (quick)." },
      size: { type: 'number', description: "The picture's longer side in px (sets the quality's size)." },
      samples: { type: 'number', description: 'Samples per pixel (sets the quality’s samples).' },
      aspect: { type: 'number', description: 'Width / height, e.g. 1.25 (default 4:3 = 1.333).' },
      ...cameraProps,
      fit: { type: 'boolean' },
      light: { type: 'boolean', description: 'The bulb on or off (taken apart, it is off unless this says on).' },
      denoise: { type: 'boolean', description: 'Also the denoised picture (default true).' },
      wait_seconds: { type: 'number' },
    }),
    run: (a) =>
      startJob(
        'render',
        async (j) => {
          const kind = a.quality === 'preview' ? 'preview' : 'final';
          if (a.size || a.samples) {
            const now = await call('renderSettings');
            await call('setRender', { [kind]: { size: a.size ?? now[kind].size, samples: a.samples ?? now[kind].samples } });
          }
          if (typeof a.light === 'boolean') await call('setRender', { light: a.light });
          const frame = a.azimuth !== undefined || a.elevation !== undefined || a.zoom !== undefined ? { azimuth: a.azimuth ?? 0, elevation: a.elevation ?? 3.4, zoom: a.zoom ?? 1 } : null;
          const o = { kind, aspect: a.aspect || 4 / 3, frame, fit: Boolean(a.fit), denoise: a.denoise !== false, light: a.light };
          await browser.ready();
          const r = await browser.eval(`(async () => { const r = await window.easycad.render(${JSON.stringify(o)}); r.small = await (${SHRINK})(r.denoised || r.png, 1024); return r; })()`);
          const project = await call('status');
          const file = resolvePath(a.out || `${slug(project.project)}-render-${stamp()}.png`);
          const base = file.replace(/\.png$/i, '');
          j.files.push(write(`${base}.png`, fromDataUrl(r.png)));
          if (r.denoised) j.files.push(write(`${base}-denoised.png`, fromDataUrl(r.denoised)));
          j.files.push(write(`${base}.easycad`, await call('save')));
          const note = `${r.state === 'done' ? 'Rendered' : 'Stopped at'} ${r.samples} samples, ${r.width}×${r.height}, ${Math.round(r.seconds)} s.${r.denoiseError ? ` Not denoised: ${r.denoiseError}.` : ''}\nWrote:\n${j.files.join('\n')}`;
          return { content: [text(note), image(r.small)] };
        },
        a.wait_seconds,
      ),
  },
  {
    name: 'render_status',
    description: 'Waits for the render (or sheet) under way, up to `wait_seconds` (default 50), and gives its result or progress.',
    inputSchema: obj({ wait_seconds: { type: 'number' } }),
    run: async (a) => {
      if (!job) return { content: [text('No render has been started.')] };
      const j = job;
      const until = Date.now() + Math.max(0, Number(a.wait_seconds ?? 50)) * 1000;
      while (!j.done && Date.now() < until) await sleep(500);
      return jobReport(j);
    },
  },
  {
    name: 'stop_render',
    description: 'Stops the render under way; the picture so far is still written.',
    inputSchema: obj({}),
    run: async () => {
      await browser.eval('window.easycad.stopRender()');
      return { content: [text('Stopped.')] };
    },
  },
  {
    name: 'sheet',
    description:
      "Variants side by side in one labelled picture, to compare designs: each variant is { label, values (settings), looks (per part), render (render settings) } on top of the project as it is; afterwards everything goes back. how: 'preview' (quick render, light and wall as set) or 'look' (the 3D view, instant). Writes the picture (out) and returns it. Save a variant worth keeping with set_settings + save_project.",
    inputSchema: obj({
      variants: { type: 'array', minItems: 1, maxItems: 24, items: obj({ label: { type: 'string' }, values: { type: 'object', additionalProperties: true }, looks: { type: 'object', additionalProperties: true }, render: { type: 'object', additionalProperties: true } }, ['label']) },
      how: { type: 'string', enum: ['preview', 'look'] },
      out: { type: 'string' },
      columns: { type: 'number' },
      cell: { type: 'number', description: 'Each picture’s longer side, px (default 480).' },
      samples: { type: 'number', description: 'Samples per preview (default the preview’s).' },
      aspect: { type: 'number' },
      ...cameraProps,
      wait_seconds: { type: 'number' },
    }),
    run: (a) =>
      startJob(
        'sheet',
        async (j) => {
          const frame = a.azimuth !== undefined || a.elevation !== undefined || a.zoom !== undefined ? { azimuth: a.azimuth ?? 0, elevation: a.elevation ?? 3.4, zoom: a.zoom ?? 1 } : null;
          await browser.ready();
          const o = { how: a.how || 'preview', columns: a.columns, cell: a.cell, samples: a.samples, aspect: a.aspect || 0.8, frame };
          const r = await browser.eval(`(async () => { const r = await window.easycad.sheet(${JSON.stringify(a.variants)}, ${JSON.stringify(o)}); r.small = await (${SHRINK})(r.png, 1600); return r; })()`);
          const project = await call('status');
          j.files.push(write(resolvePath(a.out || `${slug(project.project)}-sheet-${stamp()}.png`), fromDataUrl(r.png)));
          return { content: [text(`Wrote ${j.files[0]}${r.notes?.length ? `\nNotes: ${r.notes.join('\n')}` : ''}`), image(r.small)] };
        },
        a.wait_seconds,
      ),
  },
];

// -------------------------------------------------------------------------------------------
// MCP over stdio: JSON-RPC, a message per line
// -------------------------------------------------------------------------------------------

export const INSTRUCTIONS = `EasyCAD: a parametric modeller for 3D-printed lamps and other prints (toolpaths, G-code, path-traced renders). These tools drive the live app in a browser of their own on this computer.
- Start with open_project (a .easycad file, or a template); its folder is where files go.
- Change things with set_settings (find names with list_settings and a filter), set_looks (colours, materials, bulb), render_settings (light, camera, wall, quality), or the recipe itself (read_recipe, edit_recipe).
- Check a shape with look (instant). Compare designs with sheet. render writes the PNG, the denoised PNG and the .easycad it was made from; a long one goes on after the call returns (render_status).
- Keep every variant the user may want again as a file (save_project), never only in the app.
- export_files writes G-code. easycad_guide has the whole workflow.`;

/** Answers one JSON-RPC request; null for a notification. */
export async function handle(msg, tools = TOOLS) {
  const { id, method, params } = msg;
  if (id === undefined || id === null) return null;
  const reply = (result) => ({ jsonrpc: '2.0', id, result });
  const fail = (code, message) => ({ jsonrpc: '2.0', id, error: { code, message } });
  if (method === 'initialize') {
    return reply({
      protocolVersion: params?.protocolVersion || '2025-06-18',
      capabilities: { tools: {} },
      serverInfo: { name: 'easycad', title: 'EasyCAD', version: CONNECTOR_VERSION },
      instructions: INSTRUCTIONS,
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
      return reply({ content: [{ type: 'text', text: String(err?.message || err) }], isError: true });
    }
  }
  if (method === 'resources/list') return reply({ resources: [] });
  if (method === 'prompts/list') return reply({ prompts: [] });
  return fail(-32601, `No method ${method}`);
}

/** Serves MCP on stdin/stdout until stdin closes. */
export function serve() {
  let buf = '';
  process.stdin.setEncoding('utf8');
  process.stdin.on('data', (chunk) => {
    buf += chunk;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, at).trim();
      buf = buf.slice(at + 1);
      if (!line) continue;
      let msg;
      try {
        msg = JSON.parse(line);
      } catch {
        process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } })}\n`);
        continue;
      }
      handle(msg).then((out) => out && process.stdout.write(`${JSON.stringify(out)}\n`));
    }
  });
  process.stdin.on('end', () => {
    browser.stop();
    process.exit(0);
  });
  for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => (browser.stop(), process.exit(0)));
  log(`connector ${CONNECTOR_VERSION}, app ${SITE}`);
}

// Run directly (node easycad-mcp.mjs) or from the launcher (which calls serve()).
if (process.argv[1] && import.meta.url.endsWith(path.basename(process.argv[1])) && path.basename(process.argv[1]) === 'easycad-mcp.mjs') serve();
