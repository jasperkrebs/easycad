// The Templates page: every template as a picture of its toolpath, its name underneath
// (docs/templates.md). Opening one starts a new project; from here the project can also become
// a template's new default or a new template, and templates can be taken out.
//
// The pictures are made in the app: each template runs once in an engine of its own (so the
// project's runs never wait for them), and the drawing is kept on this device until the template
// changes.

import { el } from './dom.js';
import { fingerprint } from './templates.js';
import { galleryOrder } from './template-changes.js';

const THUMBS_KEY = 'easycad.templateThumbs';
/** At most this many points in a picture. */
const MAX_POINTS = 2500;

/**
 * A toolpath (or curves) drawn from the front right and a little above, fitted into a 100 × 100
 * square: an SVG path's `d`. Empty when there's nothing to draw.
 * @param {{ points: Float32Array | number[], starts: Uint32Array | number[] } | null | undefined} lines
 */
export function thumbPath(lines) {
  if (!lines || lines.points.length < 6) return '';
  const { points, starts } = lines;
  const n = points.length / 3;
  const step = Math.max(1, Math.ceil(n / MAX_POINTS));
  // Turned 35° about the vertical, looked at from 25° above.
  const a = (-35 * Math.PI) / 180;
  const e = (25 * Math.PI) / 180;
  const [ca, sa, ce, se] = [Math.cos(a), Math.sin(a), Math.cos(e), Math.sin(e)];
  /** @type {number[][]} */
  const runs = [];
  let minU = Infinity;
  let maxU = -Infinity;
  let minV = Infinity;
  let maxV = -Infinity;
  for (let k = 0; k < starts.length; k++) {
    const from = starts[k];
    const to = k + 1 < starts.length ? starts[k + 1] : n;
    if (to - from < 2) continue;
    const run = [];
    for (let i = from; i < to; i += step) push(run, i);
    if ((to - 1 - from) % step) push(run, to - 1);
    runs.push(run);
  }
  function push(run, i) {
    const x = points[3 * i];
    const y = points[3 * i + 1];
    const z = points[3 * i + 2];
    const u = x * ca - y * sa;
    const depth = x * sa + y * ca;
    const v = -(z * ce + depth * se);
    if (!Number.isFinite(u) || !Number.isFinite(v)) return;
    run.push(u, v);
    minU = Math.min(minU, u);
    maxU = Math.max(maxU, u);
    minV = Math.min(minV, v);
    maxV = Math.max(maxV, v);
  }
  if (!Number.isFinite(minU)) return '';
  const size = Math.max(maxU - minU, maxV - minV, 1e-6);
  const scale = 92 / size;
  const offU = 50 - ((minU + maxU) / 2) * scale;
  const offV = 50 - ((minV + maxV) / 2) * scale;
  const f = (t) => (Math.round(t * 10) / 10).toString();
  return runs
    .filter((r) => r.length >= 4)
    .map((r) => {
      let d = `M${f(r[0] * scale + offU)} ${f(r[1] * scale + offV)}`;
      for (let i = 2; i < r.length; i += 2) d += `L${f(r[i] * scale + offU)} ${f(r[i + 1] * scale + offV)}`;
      return d;
    })
    .join('');
}

/** @param {string} d */
function thumbSvg(d) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 100 100');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', d);
  path.setAttribute('fill', 'none');
  path.setAttribute('stroke', 'var(--accent)');
  path.setAttribute('stroke-width', '0.35');
  path.setAttribute('stroke-linejoin', 'round');
  path.setAttribute('vector-effect', 'non-scaling-stroke');
  svg.append(path);
  return svg;
}

/**
 * @param {{
 *   templates: () => { id: string, name: string }[],
 *   current: () => string,
 *   makeEngine: () => { ready: Promise<any>, evaluate: (source: string, values: object, quality: 'preview' | 'final') => Promise<any> },
 *   text: (id: string) => Promise<string | null>,
 *   pick: (id: string) => void,
 *   manage: (t: { id: string, name: string, parent?: string }) => void,
 * }} o
 */
export function createGallery(o) {
  const dialog = /** @type {HTMLDialogElement} */ (document.getElementById('gallery'));
  const grid = /** @type {HTMLElement} */ (document.getElementById('galleryGrid'));
  const manage = /** @type {HTMLButtonElement} */ (document.getElementById('galleryManage'));
  /** @type {ReturnType<typeof o.makeEngine> | null} */
  let engine = null;
  /** Pictures being made, by id. */
  const making = new Map();

  /** @returns {Record<string, { print: string, d: string }>} */
  function stored() {
    try {
      return JSON.parse(localStorage.getItem(THUMBS_KEY) || '{}') || {};
    } catch {
      return {};
    }
  }
  function store(id, entry) {
    const all = stored();
    all[id] = entry;
    try {
      localStorage.setItem(THUMBS_KEY, JSON.stringify(all));
    } catch {
      // Full: the pictures are made again next time.
    }
  }

  /** The picture of a template's default toolpath ('' when it draws nothing). */
  async function picture(id) {
    const text = await o.text(id);
    if (text === null) return '';
    const print = fingerprint(text);
    const kept = stored()[id];
    if (kept && kept.print === print) return kept.d;
    if (!making.has(id)) {
      making.set(
        id,
        (async () => {
          engine ||= o.makeEngine();
          await engine.ready;
          const r = await engine.evaluate(text, {}, 'preview');
          const d = thumbPath(r?.paths?.points?.length ? r.paths : r?.curves);
          store(id, { print, d });
          return d;
        })().finally(() => making.delete(id)),
      );
    }
    return making.get(id);
  }

  function render() {
    grid.replaceChildren();
    const current = o.current();
    // One at a time, in order: the engine runs them one after another anyway.
    let chain = Promise.resolve();
    const all = o.templates();
    for (const { t, variant } of galleryOrder(all)) {
      const thumb = el('div', { className: 'thumb' }, [document.createTextNode(t.name.slice(0, 1))]);
      const of = variant ? all.find((p) => p.id === t.parent)?.name || '' : '';
      const tile = el('button', { type: 'button', 'data-id': t.id, className: `tile${variant ? ' variant' : ''}${t.id === current ? ' current' : ''}`, title: t.name }, [
        thumb,
        el('span', { className: 'name', text: t.name }),
        of ? el('span', { className: 'of', text: `variant of ${of}` }) : null,
        el('span', { className: 'manage', text: '⋯', 'aria-hidden': 'true' }),
      ]);
      tile.addEventListener('click', () => {
        if (dialog.classList.contains('managing')) o.manage(t);
        else {
          dialog.close();
          o.pick(t.id);
        }
      });
      grid.append(tile);
      chain = chain.then(() =>
        picture(t.id)
          .then((d) => d && thumb.replaceChildren(thumbSvg(d)))
          .catch(() => {}),
      );
    }
  }

  manage.addEventListener('click', () => {
    const on = !dialog.classList.contains('managing');
    dialog.classList.toggle('managing', on);
    manage.setAttribute('aria-pressed', String(on));
    manage.textContent = on ? 'Done' : 'Edit';
  });
  document.getElementById('galleryClose')?.addEventListener('click', () => dialog.close());
  dialog.addEventListener('close', () => {
    dialog.classList.remove('managing');
    manage.setAttribute('aria-pressed', 'false');
    manage.textContent = 'Edit';
  });

  return {
    open() {
      render();
      if (!dialog.open) dialog.showModal();
    },
    render,
    close: () => dialog.close(),
  };
}
