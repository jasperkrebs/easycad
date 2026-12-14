// Renders for the connector on a computer of your own (node.mjs): a queue of jobs, one at a
// time, each the app in a headless browser on this computer's graphics card (the desktop
// connector's browser driver), its pictures kept for download. docs/mac-server.md.

import os from 'node:os';
import path from 'node:path';
import { Browser, SHRINK } from '../web/connector/easycad-mcp.mjs';

/**
 * @typedef {object} RenderJob
 * @property {string} id
 * @property {string} project
 * @property {'queued' | 'running' | 'done' | 'failed' | 'stopped'} state
 * @property {number} queued
 * @property {number} started
 * @property {number} finished
 * @property {string} error
 * @property {{ name: string, id: string }[]} files kept files (store.keepFile ids)
 * @property {string} small the picture, small, as a JPEG data URL (for Claude to see)
 * @property {string} note
 */

const fromDataUrl = (url) => new Uint8Array(Buffer.from(String(url).slice(String(url).indexOf(',') + 1), 'base64'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const slug = (s) => String(s).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'project';

/**
 * @param {{ keepFile: (name: string, data: Uint8Array) => Promise<string> }} store
 * @param {{ browser?: any, log?: (...a: any[]) => void }} [o] a stand-in browser for tests
 */
export function createRenderer(store, o = {}) {
  // Its own browser profile, apart from the desktop connector's (both can run on one computer).
  process.env.EASYCAD_PROFILE ||= path.join(os.homedir(), '.easycad', 'server-browser');
  const browser = o.browser || new Browser();
  const log = o.log || ((...a) => process.stderr.write(`[easycad render] ${a.join(' ')}\n`));
  /** @type {RenderJob[]} */
  const jobs = [];
  /** @type {Map<string, any>} */
  const work = new Map();
  let running = false;

  const newId = () => [...crypto.getRandomValues(new Uint8Array(8))].map((b) => b.toString(16).padStart(2, '0')).join('');

  async function runOne(job, w) {
    const call = (name, ...args) => browser.call(name, ...args);
    await browser.ready();
    const opened = await call('open', w.text, w.project);
    if (opened && opened.ok === false) throw new Error(`the project doesn't run: ${(opened.errors || []).join('; ')}`);
    const a = w.options;
    const kind = a.quality === 'preview' ? 'preview' : 'final';
    if (a.settings && typeof a.settings === 'object') await call('setRender', a.settings);
    if (a.size || a.samples) {
      const now = await call('renderSettings');
      await call('setRender', { [kind]: { size: a.size ?? now[kind].size, samples: a.samples ?? now[kind].samples } });
    }
    if (typeof a.light === 'boolean') await call('setRender', { light: a.light });
    if (a.apart !== undefined) await call('assembly', Number(a.apart) || 0);
    const frame = a.azimuth !== undefined || a.elevation !== undefined || a.zoom !== undefined ? { azimuth: a.azimuth ?? 0, elevation: a.elevation ?? 3.4, zoom: a.zoom ?? 1 } : null;
    const r = await browser.eval(`(async () => { const r = await window.easycad.render(${JSON.stringify({ kind, aspect: a.aspect || 4 / 3, frame, fit: frame ? false : a.fit !== false, denoise: a.denoise !== false, light: a.light })}); r.small = await (${SHRINK})(r.denoised || r.png, 1024); return r; })()`);
    const base = `${slug(w.project)}-render-${new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '')}`;
    job.files.push({ name: `${base}.png`, id: await store.keepFile(`${base}.png`, fromDataUrl(r.png)) });
    if (r.denoised) job.files.push({ name: `${base}-denoised.png`, id: await store.keepFile(`${base}-denoised.png`, fromDataUrl(r.denoised)) });
    const file = await call('save');
    job.files.push({ name: `${base}.easycad`, id: await store.keepFile(`${base}.easycad`, new TextEncoder().encode(file)) });
    job.small = r.small;
    job.note = `${r.state === 'done' ? 'Rendered' : 'Stopped at'} ${r.samples} samples, ${r.width}×${r.height}, ${Math.round(r.seconds)} s.${r.denoiseError ? ` Not denoised: ${r.denoiseError}.` : ''}`;
    return r.state === 'done' ? 'done' : 'stopped';
  }

  async function pump() {
    if (running) return;
    running = true;
    try {
      for (let job = jobs.find((j) => j.state === 'queued'); job; job = jobs.find((j) => j.state === 'queued')) {
        const w = work.get(job.id);
        job.state = 'running';
        job.started = Date.now();
        log('rendering', job.id, job.project);
        try {
          job.state = await runOne(job, w);
        } catch (err) {
          job.state = 'failed';
          job.error = String(err?.message || err);
          log('failed', job.id, job.error);
        }
        job.finished = Date.now();
        work.delete(job.id);
      }
    } finally {
      running = false;
    }
  }

  return {
    /** Graphics the browser renders on ('' until it has started). */
    gpu: () => browser.gpu || '',

    /**
     * Queues a render of a project file; its job.
     * @param {{ project: string, text: string, options: any }} w
     */
    start(w) {
      // Old jobs go (their files stay downloadable for 30 days).
      while (jobs.length > 50) jobs.shift();
      const job = /** @type {RenderJob} */ ({ id: newId(), project: w.project, state: 'queued', queued: Date.now(), started: 0, finished: 0, error: '', files: [], small: '', note: '' });
      jobs.push(job);
      work.set(job.id, w);
      pump();
      return job;
    },

    /** A job by id, or the newest. */
    job(id) {
      return id ? jobs.find((j) => j.id === id) || null : jobs[jobs.length - 1] || null;
    },

    /** Its place in the queue (0: running or done). */
    position(job) {
      return job.state === 'queued' ? jobs.filter((j) => j.state === 'queued').indexOf(job) + 1 : 0;
    },

    /** The render under way's progress. */
    async progress() {
      return browser.call('renderProgress').catch(() => null);
    },

    /** Waits up to `ms` for a job to finish. */
    async wait(job, ms) {
      const until = Date.now() + ms;
      while ((job.state === 'queued' || job.state === 'running') && Date.now() < until) await sleep(500);
      return job;
    },

    /** Stops a job: a queued one never starts; a running one stops (its picture so far is kept). */
    async stop(job) {
      if (job.state === 'queued') {
        job.state = 'stopped';
        work.delete(job.id);
      } else if (job.state === 'running') await browser.eval('window.easycad.stopRender()');
    },

    close() {
      browser.stop?.();
    },
  };
}
