// The app's commands for agents: `window.easycad`.
//
// What the Chat tab's agent can do, and what a person does in the tabs, as one call each, for an
// agent outside the app: a browser agent (one JavaScript call), or the EasyCAD connector
// (`connector/`, which drives this page in a browser of its own). No clicks, no file dialogs, no
// downloads: files go in and come out as text or base64, and a render's call returns when the
// picture is done. Every change is the project's: saved with `save()`, the file reopens as it was
// rendered. docs/agents.md has the whole story.

import { applyEdits, numbered, runStatus } from './agent.js';
import { checkValues } from './settings.js';

/** The command set's version: the connector checks it (a newer connector may need a newer page). */
export const API_VERSION = 1;

/**
 * @typedef {object} ApiApp what the app hands the commands
 * @property {() => any} state
 * @property {{ id: string, name: string }[]} templates
 * @property {(id: string) => Promise<void>} openTemplate
 * @property {(whole: boolean) => Promise<string>} makeTemplateDefault
 * @property {(name: string, o?: { variant?: boolean }) => Promise<string>} saveAsTemplate
 * @property {(whole: boolean, remove: boolean) => Promise<string>} mergeVariant
 * @property {(id: string) => Promise<{ sha: string, date: string, what: string }[]>} templateHistory
 * @property {(id: string, sha: string) => Promise<string>} restoreTemplateVersion
 * @property {(id: string, sha: string) => Promise<void>} openTemplateVersion
 * @property {(id: string) => Promise<string>} removeTemplate
 * @property {() => any[]} templateChanges
 * @property {(text: string, name?: string) => Promise<void>} openProjectFile
 * @property {() => Promise<string>} projectFileText
 * @property {(text: string) => Promise<any>} applyRecipe
 * @property {(values: Record<string, unknown>) => Promise<any>} applyValues
 * @property {(id?: string, settings?: any, material?: string) => Promise<{ printer: string, notes: string[] }>} setPrinter
 * @property {(show: string) => string} look
 * @property {(which: string) => Promise<{ name: string, data: Uint8Array }>} exportFile
 * @property {() => { which: string, name: string, what: string }[]} files
 * @property {() => { parts: Record<string, any>, plastics: string[], bulb: string | null, bulbs: string[] }} looks
 * @property {(part: string, update: any) => string | null} setLook
 * @property {(id: string | null) => string | null} setBulb
 * @property {() => any} renderSettings
 * @property {(update: any) => any} changeRender
 * @property {(u: number) => void} setAssembly
 * @property {() => number} assembly
 * @property {(o: RenderOptions) => Promise<RenderResult>} render
 * @property {() => void} stopRender
 * @property {() => any} renderProgress
 */

/**
 * @typedef {object} RenderOptions
 * @property {'preview' | 'final'} [kind]
 * @property {number} [aspect] width / height (0: the window's)
 * @property {{ azimuth?: number, elevation?: number, zoom?: number } | null} [frame]
 * @property {boolean} [fit]
 * @property {boolean} [denoise]
 * @property {any} [light] the bulb on or off, after Prepare (taken apart, it turns it off)
 */

/** @typedef {{ png: string, denoised: string | null, state: string, samples: number, seconds: number, width: number, height: number, denoiseError?: string }} RenderResult */

/**
 * The commands, on `window.easycad`.
 * @param {ApiApp} app
 */
export function createApi(app) {
  /** A command that filed something: an error becomes a thrown one. */
  const done = (/** @type {string} */ error) => {
    if (error) throw new Error(error);
    return { filed: true };
  };
  /** One command at a time (a render, a run): the next waits. */
  let queue = Promise.resolve();
  const one = (f) => {
    const next = queue.then(f, f);
    queue = next.catch(() => {});
    return next;
  };

  /** The run's result, short: what an agent needs to go on. */
  const ran = (result) => {
    if (!result) return { ok: false, status: 'The recipe could not be run (the engine stopped).', errors: [] };
    const errors = result.diagnostics.filter((d) => d.severity === 'error').map((d) => `${d.line ? `line ${d.line}: ` : ''}${d.message}`);
    // The steps and settings left out (long: `settings()` and `recipe()` have them).
    const lines = runStatus(result).split('\n');
    const status = lines.filter((l, i) => !l.startsWith('Settings: ') && l !== 'Steps:' && !(l.startsWith('  ') && lines.slice(0, i).includes('Steps:') && !/ (error|warning): /.test(l)));
    return { ok: !errors.length, project: result.project, parts: (result.prints || []).map((p) => p.name), status: status.join('\n'), errors };
  };

  /** Bytes to base64 (in pieces: a big file at once overflows the call stack). */
  const base64 = (bytes) => {
    let s = '';
    for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(s);
  };

  const api = {
    version: API_VERSION,

    /** Every command, one line each (the connector and docs/agents.md say more). */
    help() {
      return Object.keys(api)
        .filter((k) => typeof api[k] === 'function')
        .join(', ');
    },

    /** Whether the engine is ready, and what's open. */
    status() {
      const s = app.state();
      return { ready: Boolean(s.last), project: s.last?.project || null, printer: s.printer, engine: s.engineInfo?.version, api: API_VERSION };
    },

    /**
     * Makes this project the new default of its template, for everyone (docs/templates.md): only
     * its setting values, or with its recipe changes too (`recipe: true`). Published by the
     * Template change workflow in a few minutes; `templateChanges()` says when it's live.
     */
    makeTemplateDefault: async ({ recipe = false } = {}) => done(await app.makeTemplateDefault(Boolean(recipe))),

    /**
     * Publishes this project as a new template called `name`, for everyone; `variant: true` makes
     * it a variant of the template it came from (shown with it; `mergeVariant` brings it back).
     */
    saveAsTemplate: async (name, { variant = false } = {}) => done(await app.saveAsTemplate(String(name ?? ''), { variant: Boolean(variant) })),

    /**
     * From a project made from a variant: its settings become the variant's template's defaults
     * (only the values, or with its recipe changes: `recipe: true`); `remove: true` then takes
     * the variant out of the gallery.
     */
    mergeVariant: async ({ recipe = false, remove = false } = {}) => done(await app.mergeVariant(Boolean(recipe), Boolean(remove))),

    /** A template's versions, newest first: `{ sha, date, what }`. */
    templateHistory: (id) => app.templateHistory(String(id ?? '')),

    /** A new project from a template as it was at version `sha` (from `templateHistory`). */
    openTemplateVersion: async (id, sha) => {
      await app.openTemplateVersion(String(id ?? ''), String(sha ?? ''));
      return { opened: true };
    },

    /** Makes a template what it was at version `sha` again, for everyone (a new version). */
    restoreTemplateVersion: async (id, sha) => done(await app.restoreTemplateVersion(String(id ?? ''), String(sha ?? ''))),

    /** Takes a template out of the gallery (its file stays, for projects made from it). */
    removeTemplate: async (id) => done(await app.removeTemplate(String(id ?? ''))),

    /** The template changes filed from this device and where each has got to. */
    templateChanges: () => app.templateChanges(),

    /** The templates a new project can start from. */
    templates() {
      return app.templates.map(({ id, name }) => ({ id, name }));
    },

    /** A new project from a template. */
    newProject: (id) =>
      one(async () => {
        if (!app.templates.some((t) => t.id === id)) throw new Error(`No template "${id}". Templates: ${app.templates.map((t) => t.id).join(', ')}`);
        await app.openTemplate(id);
        return ran(app.state().last);
      }),

    /** Opens a project file's text (its recipe, printer, colours and render settings). */
    open: (text, name = '') =>
      one(async () => {
        if (typeof text !== 'string' || !text.trim()) throw new Error('open needs the project file as text');
        await app.openProjectFile(text, name);
        return ran(app.state().last);
      }),

    /** The project as its file: everything to open it again as it is (render settings too). */
    save: () => one(() => app.projectFileText()),

    /** The recipe, with line numbers when asked (to edit by line). */
    recipe(lines = false) {
      const s = app.state();
      return lines ? numbered(s.source) : s.source;
    },

    /** Replaces the whole recipe and runs it. */
    writeRecipe: (text) => one(async () => ran(await app.applyRecipe(String(text)))),

    /** Edits the recipe by exact text ({ old, new }, each once in it), all or none, and runs it. */
    editRecipe: (edits) =>
      one(async () => {
        const edited = applyEdits(app.state().source, edits);
        if (edited.error) return { ok: false, status: edited.error, errors: [edited.error] };
        return ran(await app.applyRecipe(edited.text));
      }),

    /** The settings window's settings: name, label, kind, value, range, unit, choices. */
    settings() {
      const s = app.state();
      return (s.last?.params || []).map((p) => {
        /** @type {any} */
        const out = { name: p.name, label: p.label, kind: p.kind, value: s.values[p.name] ?? p.value };
        for (const k of ['min', 'max', 'step', 'unit', 'choices', 'group']) if (p[k] !== undefined && p[k] !== '') out[k] = p[k];
        return out;
      });
    },

    /** Moves settings (each in its own unit), clamped to their ranges, and runs the recipe. */
    set: (values) =>
      one(async () => {
        const { values: ok, notes } = checkValues(app.state().last?.params || [], values);
        if (!Object.keys(ok).length) return { ok: false, status: 'Nothing changed.', errors: notes };
        return { ...ran(await app.applyValues(ok)), notes };
      }),

    /** The printer: which, a material profile (the Ginger G1's), settings by key, the scale the
     * print is saved at (N for 1:N); all optional. */
    printer: (o = {}) => one(() => app.setPrinter(o.printer, o.settings, o.material, o.scale)),

    /** The files the project makes: G-code per part (and Bambu's .gcode.3mf), and its exports. */
    files() {
      return app.files();
    },

    /** One of `files()` (by its `which`), as base64. */
    exportFile: (which) =>
      one(async () => {
        const file = await app.exportFile(String(which));
        return { name: file.name, bytes: file.data.length, base64: base64(file.data) };
      }),

    /** The 3D view as a picture of four views (JPEG data URL): 'shape', 'toolpath' or 'both'. */
    look: (show = 'shape') => one(async () => app.look(show)),

    /** The parts' looks (colour, opacity, material), the plastics there are, the bulb. */
    looks() {
      return app.looks();
    },

    /** A part's look: { color: '#rrggbb', opacity: 0.05–1, material: { plastic, … } }. */
    setLook(part, update) {
      const error = app.setLook(String(part), update || {});
      if (error) throw new Error(error);
      return app.looks().parts[part];
    },

    /** The bulb (an id from `looks().bulbs`, or null for the socket's own). */
    setBulb(id) {
      const error = app.setBulb(id);
      if (error) throw new Error(error);
      return app.looks().bulb;
    },

    /** The Render tab's settings (light, lumens, camera, wall, floor, quality, denoise…). */
    renderSettings() {
      return app.renderSettings();
    },

    /** Changes render settings (any of `renderSettings()`'s, nested ones merged); returns them all. */
    setRender(update) {
      const now = app.renderSettings();
      /** @type {any} */
      const next = { ...update };
      for (const k of ['wall', 'floor', 'ceiling', 'camera', 'preview', 'final']) if (update && typeof update[k] === 'object') next[k] = { ...now[k], ...update[k] };
      return app.changeRender(next);
    },

    /** How far taken apart: 0 assembled, 1 exploded. */
    assembly(u) {
      if (u !== undefined) app.setAssembly(Number(u) || 0);
      return app.assembly();
    },

    /**
     * Renders and returns when done: the picture as rendered and denoised, PNG data URLs.
     * `kind` 'final' (the render's size and samples) or 'preview'; `aspect` width / height;
     * `frame` { azimuth, elevation, zoom } in degrees, or `fit` for the view set; `denoise`.
     * @param {RenderOptions} [o]
     */
    render: (o = {}) => one(() => app.render(o)),

    /** Stops a render under way (the picture so far is kept). */
    stopRender() {
      app.stopRender();
    },

    /** The render's progress: state, samples, target, seconds. */
    renderProgress() {
      return app.renderProgress();
    },

    /**
     * Variants side by side, one picture: each `{ label, values?, looks?, render? }` is set,
     * previewed (or `look`ed: `how: 'look'`) and put in a labelled grid; then everything goes
     * back as it was. Returns a PNG data URL.
     * @param {{ label: string, values?: Record<string, unknown>, looks?: Record<string, any>, render?: any }[]} variants
     * @param {{ how?: 'preview' | 'look', columns?: number, cell?: number, aspect?: number, frame?: any, samples?: number }} [o]
     */
    sheet: (variants, o = {}) =>
      one(async () => {
        if (!Array.isArray(variants) || !variants.length) throw new Error('sheet needs a list of variants');
        const before = { values: { ...app.state().values }, looks: structuredClone(app.looks().parts), render: app.renderSettings() };
        const cell = Math.min(1024, Math.max(160, Number(o.cell) || 480));
        const aspect = Number(o.aspect) || 1;
        const pictures = [];
        try {
          for (const v of variants.slice(0, 24)) {
            const notes = [];
            if (v.values) {
              const { values, notes: n } = checkValues(app.state().last?.params || [], v.values);
              notes.push(...n);
              if (Object.keys(values).length) {
                const r = ran(await app.applyValues(values));
                if (!r.ok) notes.push(...r.errors);
              }
            }
            for (const [part, look] of Object.entries(v.looks || {})) {
              const e = app.setLook(part, look);
              if (e) notes.push(e);
            }
            let url;
            if (o.how === 'look') url = app.look('shape');
            else {
              app.changeRender({ ...before.render, ...(v.render || {}), preview: { size: cell, samples: Math.max(1, Number(o.samples) || before.render.preview.samples) } });
              url = (await app.render({ kind: 'preview', aspect, frame: o.frame ?? null, fit: !o.frame, light: v.render?.light })).png;
            }
            pictures.push({ label: String(v.label || pictures.length + 1), url, notes });
          }
        } finally {
          for (const [part, look] of Object.entries(before.looks)) app.setLook(part, look);
          app.changeRender(before.render);
          await app.applyValues(before.values);
        }
        return { png: await grid(pictures, Number(o.columns) || Math.ceil(Math.sqrt(pictures.length)), cell, o.how === 'look' ? 1 : aspect), notes: pictures.filter((p) => p.notes.length).map((p) => `${p.label}: ${p.notes.join('; ')}`) };
      }),
  };

  return api;
}

/**
 * Pictures in a labelled grid on white, as a PNG data URL.
 * @param {{ label: string, url: string }[]} pictures
 */
async function grid(pictures, columns, cell, aspect) {
  const [w, h] = aspect >= 1 ? [cell, Math.round(cell / aspect)] : [Math.round(cell * aspect), cell];
  const label = 28;
  const rows = Math.ceil(pictures.length / columns);
  const out = document.createElement('canvas');
  out.width = columns * w;
  out.height = rows * (h + label);
  const ctx = /** @type {CanvasRenderingContext2D} */ (out.getContext('2d'));
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, out.width, out.height);
  ctx.font = '16px sans-serif';
  ctx.textBaseline = 'middle';
  for (let i = 0; i < pictures.length; i++) {
    const [x, y] = [(i % columns) * w, Math.floor(i / columns) * (h + label)];
    const img = new Image();
    img.src = pictures[i].url;
    await img.decode();
    // Whole, in its cell (a look is square, a preview the sheet's shape).
    const k = Math.min(w / img.width, h / img.height);
    ctx.drawImage(img, x + (w - img.width * k) / 2, y + label + (h - img.height * k) / 2, img.width * k, img.height * k);
    ctx.fillStyle = '#222222';
    ctx.fillText(pictures[i].label, x + 8, y + label / 2, w - 16);
  }
  return out.toDataURL('image/png');
}
