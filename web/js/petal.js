// The Petal's own editors in its settings window: the Thread Lampshade Sketcher's way of drawing
// the shade (docs/petal.md, "Editors"). They replace the plain tables of the Petal's three list
// settings and edit exactly those settings (plus the height, for the globe), through the same
// change as every other setting, so the recipe text stays the source of truth:
// - profile: the shade's silhouette, both sides, with handles (drag, double-click to add or
//   remove, corners), its presets and the globe, its widest diameter and the selected handle in mm;
// - wing_curve: how wide the wings are along the wing zone;
// - path: the wings' way in to the socket, drawn to true scale, red where it's steeper than the
//   max overhang.
// While a handle moves the engine runs at preview quality; letting go is one final change.

import { el } from './dom.js';

/** The template's project name, and the one it had before 29 Nov 2026 (old project files). */
export const PETAL_PROJECTS = ['Petal', 'Thread pendant'];

/** Whether an engine result is a Petal. @param {{ project?: string | null }} result */
export const isPetalProject = (result) => PETAL_PROJECTS.includes(String(result?.project ?? ''));

/** Redraws of the editors on screen (they read the other settings live: height, line, socket…). */
const redraws = new Set();

/** Redraws every Petal editor: after each engine run, so the bands and scales follow. */
export function petalRedraw() {
  for (const f of redraws) f();
}

// ---- Curves: a monotone cubic through the points (never overshooting), split at corners, as
// the engine reads them (crates/core/src/pendant.rs).

/** @param {number[]} xs @param {number[]} ys @returns {(x: number) => number} */
function monotone(xs, ys) {
  const n = xs.length;
  if (n === 1) return () => ys[0];
  const d = [];
  for (let i = 0; i < n - 1; i++) d.push((ys[i + 1] - ys[i]) / Math.max(xs[i + 1] - xs[i], 1e-9));
  const m = new Array(n).fill(0);
  m[0] = d[0];
  m[n - 1] = d[n - 2];
  for (let i = 1; i < n - 1; i++) m[i] = d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2;
  for (let i = 0; i < n - 1; i++) {
    if (d[i] === 0) {
      m[i] = 0;
      m[i + 1] = 0;
      continue;
    }
    const a = m[i] / d[i];
    const b = m[i + 1] / d[i];
    const s = a * a + b * b;
    if (s > 9) {
      const t = 3 / Math.sqrt(s);
      m[i] = t * a * d[i];
      m[i + 1] = t * b * d[i];
    }
  }
  return (x) => {
    if (x <= xs[0]) return ys[0];
    if (x >= xs[n - 1]) return ys[n - 1];
    let i = 0;
    while (x > xs[i + 1]) i++;
    const h = xs[i + 1] - xs[i];
    const t = (x - xs[i]) / h;
    const t2 = t * t;
    const t3 = t2 * t;
    return (2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h * m[i] + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h * m[i + 1];
  };
}

/**
 * A curve through rows [x, y] or [x, y, corner], as a function of x.
 * @param {number[][]} rows
 * @returns {(x: number) => number}
 */
export function curveFn(rows) {
  const p = rows.filter((r) => Number.isFinite(r[0]) && Number.isFinite(r[1])).sort((a, b) => a[0] - b[0]);
  if (!p.length) return () => 0;
  const pieces = [];
  let cur = [p[0]];
  for (let i = 1; i < p.length; i++) {
    cur.push(p[i]);
    if ((p[i][2] ?? 0) !== 0 && i < p.length - 1) {
      pieces.push(cur);
      cur = [p[i]];
    }
  }
  pieces.push(cur);
  const fns = pieces.map((g) => ({ x1: g[g.length - 1][0], f: monotone(g.map((q) => q[0]), g.map((q) => q[1])) }));
  return (x) => {
    for (const s of fns) if (x <= s.x1) return s.f(x);
    return fns[fns.length - 1].f(x);
  };
}

/** The widest radius of a profile (bead middle). @param {number[][]} rows */
export function maxRadius(rows) {
  const f = curveFn(rows);
  let m = 0;
  for (let i = 0; i <= 200; i++) m = Math.max(m, f(i / 200));
  return m;
}

/**
 * A true sphere through a widest radius, cut at two openings (fractions of that radius, as seen in
 * use: the Petal hangs as it's printed). Its rows and height.
 * @param {number} R the widest radius (bead middle)
 * @param {number} top top opening, 0.05..1 of R
 * @param {number} bottom bottom opening, 0.05..1 of R
 * @returns {{ rows: number[][], height: number }}
 */
export function globe(R, top, bottom) {
  const cl = (v) => Math.min(1, Math.max(0.05, v));
  const th0 = Math.asin(cl(bottom));
  let th1 = Math.PI - Math.asin(cl(top));
  if (th1 - th0 < 0.3) th1 = th0 + 0.3; // both at 100 %: keep at least a band
  const zOf = (th) => R * (1 - Math.cos(th));
  const z0 = zOf(th0);
  const H = zOf(th1) - z0;
  const rows = Array.from({ length: 15 }, (_, i) => {
    const th = th0 + ((th1 - th0) * i) / 14;
    return [r6((zOf(th) - z0) / H), r6(R * Math.sin(th))];
  });
  return { rows, height: Math.max(80, Math.round(H / 2.5) * 2.5) };
}

const r6 = (x) => Math.round(x * 1e6) / 1e6;

/** Shapes as radius (around 52.5) against height 0..1; scaled to the current widest radius. */
const SHAPES = {
  Cylinder: { f: () => 52.5 },
  Taper: { f: (u) => 78 - 25.5 * u },
  Bulge: { f: (u) => 52.5 + 22 * Math.sin(Math.PI * Math.min(1, u / 0.9)) * (u < 0.9 ? 1 : 0) },
  Bell: { f: (u) => 52.5 + 42 * Math.pow(1 - u, 2.2) },
  Lantern: { f: (u) => 42 + 26 * Math.sin(Math.PI * u * 0.85) },
  Funnel: { f: (u) => 52.5 + 58 * Math.pow(Math.max(0, 0.6 - u) / 0.6, 1.6) },
  Flare: { rows: [[0, 92], [0.3, 52.5, 1], [0.65, 52.5], [1, 52.5]] },
  'Soft flare': { rows: [[0, 95], [0.12, 66], [0.35, 52.5, 1], [0.7, 52.5], [1, 52.5]] },
  Step: { rows: [[0, 80], [0.4, 80, 1], [0.55, 52.5, 1], [1, 52.5]] },
  Cone: { rows: [[0, 100, 1], [1, 52.5]] },
};

/** A preset's rows, at a given widest radius and number of handles. */
export function presetRows(name, R, handles) {
  const s = SHAPES[name];
  if (!s) return null;
  const rows = s.rows ? s.rows.map((r) => [...r]) : Array.from({ length: Math.max(4, handles) }, (_, i) => [i / (Math.max(4, handles) - 1), s.f(i / (Math.max(4, handles) - 1))]);
  const k = R / Math.max(1e-6, maxRadius(rows));
  return rows.map((r) => (r[2] ? [r6(r[0]), r6(r[1] * k), 1] : [r6(r[0]), r6(r[1] * k)]));
}

// ---- Drawing helpers

export const css = (name, fallback) => getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;

/**
 * A canvas that keeps its pixels sharp and its size from CSS, and the handle editing all three
 * editors share: drag a handle (x and, between its neighbours, y; the ends keep their y), double-
 * click empty space to add one or a handle to remove it, click to select.
 * @param {{ height: number, rows: () => number[][], setRows: (rows: number[][], quality: 'preview' | 'final') => void,
 *   view: (w: number, h: number) => { toPx: (row: number[]) => number[], toRow: (x: number, y: number) => number[] },
 *   draw: (cx: CanvasRenderingContext2D, v: any, w: number, h: number) => void,
 *   onSelect?: (i: number, shift: boolean) => void, clampX?: (x: number) => number }} cfg
 */
export function handleCanvas(cfg) {
  const cv = /** @type {HTMLCanvasElement} */ (el('canvas', { className: 'petal-canvas' }));
  cv.style.height = `${cfg.height}px`;
  const cx = /** @type {CanvasRenderingContext2D} */ (cv.getContext('2d'));
  let drag = -1;
  let moved = false;
  /** @type {number[][] | null} rows being dragged (local until letting go) */
  let live = null;
  const rows = () => live || cfg.rows();
  const view = () => {
    const r = cv.getBoundingClientRect();
    return cfg.view(r.width || 300, r.height || cfg.height);
  };
  const draw = () => {
    const r = cv.getBoundingClientRect();
    if (!r.width) return;
    const d = window.devicePixelRatio || 1;
    cv.width = Math.round(r.width * d);
    cv.height = Math.round(r.height * d);
    cx.setTransform(d, 0, 0, d, 0, 0);
    cx.clearRect(0, 0, r.width, r.height);
    cfg.draw(cx, { ...view(), rows: rows() }, r.width, r.height);
  };
  const hit = (e) => {
    const b = cv.getBoundingClientRect();
    const x = e.clientX - b.left;
    const y = e.clientY - b.top;
    const v = view();
    let best = -1;
    let bd = 12;
    rows().forEach((row, i) => {
      const [qx, qy] = v.toPx(row);
      const dd = Math.hypot(qx - x, qy - y);
      if (dd < bd) {
        bd = dd;
        best = i;
      }
    });
    return { best, row: v.toRow(x, y) };
  };
  cv.addEventListener('pointerdown', (e) => {
    const h = hit(e);
    cfg.onSelect?.(h.best, e.shiftKey);
    if (h.best >= 0) {
      drag = h.best;
      moved = false;
      live = cfg.rows().map((r) => [...r]);
      cv.setPointerCapture(e.pointerId);
    }
  });
  cv.addEventListener('pointermove', (e) => {
    if (drag < 0 || !live) return;
    const { row } = hit(e);
    const p = live[drag];
    p[1] = cfg.clampX ? cfg.clampX(row[1]) : row[1];
    const sorted = live.map((q) => q[0]);
    const lo = Math.min(...sorted);
    const hi = Math.max(...sorted);
    if (p[0] !== lo && p[0] !== hi) {
      const others = live.filter((q) => q !== p).map((q) => q[0]);
      const below = Math.max(0, ...others.filter((u) => u < p[0]));
      const above = Math.min(1, ...others.filter((u) => u > p[0]));
      p[0] = Math.min(above - 0.01, Math.max(below + 0.01, row[0]));
    }
    p[0] = r6(p[0]);
    p[1] = r6(p[1]);
    moved = true;
    cfg.setRows(live.map((q) => [...q]), 'preview');
    draw();
  });
  const release = () => {
    if (drag >= 0 && live && moved) cfg.setRows(live.map((q) => [...q]), 'final');
    drag = -1;
    live = null;
    draw();
  };
  cv.addEventListener('pointerup', release);
  cv.addEventListener('pointercancel', release);
  cv.addEventListener('dblclick', (e) => {
    const h = hit(e);
    const cur = cfg.rows().map((r) => [...r]);
    const us = cur.map((r) => r[0]);
    if (h.best >= 0) {
      const u = cur[h.best][0];
      if (u === Math.min(...us) || u === Math.max(...us) || cur.length <= 2) return;
      cur.splice(h.best, 1);
    } else {
      if (h.row[0] <= Math.min(...us) || h.row[0] >= Math.max(...us)) return;
      cur.push([r6(h.row[0]), r6(cfg.clampX ? cfg.clampX(h.row[1]) : h.row[1])]);
      cur.sort((a, b) => a[0] - b[0]);
    }
    cfg.setRows(cur, 'final');
    draw();
  });
  new ResizeObserver(draw).observe(cv);
  return { canvas: cv, draw };
}

export const dot = (cx, x, y, selected, corner) => {
  cx.lineWidth = 1.5;
  cx.strokeStyle = css('--text', '#e7eaf0');
  if (corner) {
    cx.fillStyle = css('--text', '#e7eaf0');
    cx.fillRect(x - 5, y - 5, 10, 10);
  } else {
    cx.beginPath();
    cx.arc(x, y, 5, 0, 7);
    cx.fillStyle = css('--card', '#181b22');
    cx.fill();
    cx.stroke();
  }
  if (selected) {
    cx.beginPath();
    cx.arc(x, y, 9, 0, 7);
    cx.strokeStyle = css('--accent', '#4f9dff');
    cx.stroke();
  }
};

/** A small labelled number field (mm, %) for the editors' own numbers. */
export function numberBox(label, unit, get, set, attrs = {}) {
  const input = /** @type {HTMLInputElement} */ (el('input', { type: 'number', className: 'petal-num', ...attrs }));
  const wrap = el('label', { className: 'petal-field' }, [el('span', { text: label }), input, el('span', { className: 'unit', text: unit })]);
  input.addEventListener('change', () => {
    const v = Number(input.value);
    if (Number.isFinite(v)) set(v);
  });
  return { wrap, input, sync: () => {
    if (document.activeElement !== input) input.value = String(get());
  } };
}

/**
 * The Petal's editors, by setting name, for renderSettings' `custom` option.
 * @param {any[]} params the engine's ParamInfo list
 * @param {Record<string, any>} values the current values (read live)
 */
export function petalEditors(params, values) {
  redraws.clear();
  const val = (name) => values[name] ?? params.find((q) => q.name === name)?.value;
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  // The bead's half width on the wall (the wall's own line, else the thread's).
  const halfLine = () => (num('wall_line', 0) > 0 ? num('wall_line', 5) : num('line', 5)) / 2;
  const socketD = () => {
    const s = String(val('socket'));
    return s === 'E14' ? 28 : s === 'custom' ? num('socket_d', 40) : 40;
  };
  return {
    profile: (p, value, change) => profileEditor(p, value, change, { val, num, halfLine }),
    wing_curve: (p, value, change) => wingEditor(p, value, change, { num, val }),
    path: (p, value, change) => pathEditor(p, value, change, { num, halfLine, socketD, val }),
  };
}

/** The shade: silhouette, handles, presets, globe, diameters. */
function profileEditor(p, value, change, { val, num, halfLine }) {
  let rows = /** @type {number[][]} */ (value.map((r) => [...r]));
  let sel = -1;
  let globeOn = false;
  const globeOpen = { top: 45, bottom: 45 };
  const setRows = (next, quality) => {
    rows = next;
    change('profile', next, quality);
  };
  const H = () => num('height', 200);
  const ed = handleCanvas({
    height: 300,
    rows: () => rows,
    setRows: (next, q) => {
      globeOn = false;
      setRows(next, q);
      sync();
    },
    clampX: (r) => Math.min(400, Math.max(5, r)),
    onSelect: (i, shift) => {
      sel = i;
      if (shift && i >= 0) {
        const next = rows.map((r) => [...r]);
        next[i] = next[i][2] ? [next[i][0], next[i][1]] : [next[i][0], next[i][1], 1];
        setRows(next, 'final');
      }
      sync();
      ed.draw();
    },
    view: (w, h) => {
      const pad = 14;
      const rmax = Math.max(60, maxRadius(rows) + halfLine()) * 1.12;
      const s = Math.min((w / 2 - pad) / rmax, (h - 2 * pad) / H());
      const cx0 = w / 2;
      const oy = h - pad;
      return {
        s,
        cx0,
        oy,
        Y: (z) => oy - z * s,
        toPx: (row) => [cx0 + row[1] * s, oy - row[0] * H() * s],
        toRow: (x, y) => [(oy - y) / s / H(), (x - cx0) / s],
      };
    },
    draw: (cx, v, w) => {
      const top = H();
      // The wing zone (light) and the grip (darker), from the top down.
      const band = (z0, z1, a) => {
        cx.fillStyle = `rgba(127,127,127,${a})`;
        cx.fillRect(0, v.Y(Math.min(top, z1)), w, v.Y(Math.max(0, z0)) - v.Y(Math.min(top, z1)));
      };
      band(top - num('wing_zone', 0), top, 0.1);
      const hide = num('hide', 35);
      band(top - hide - num('grip', 25), top - hide, 0.22);
      cx.strokeStyle = css('--border', '#2a2f3a');
      cx.lineWidth = 1;
      cx.beginPath();
      cx.moveTo(v.cx0, 0);
      cx.lineTo(v.cx0, v.oy + 10);
      cx.stroke();
      // The outer surface on both sides (the bead's outside).
      const f = curveFn(v.rows);
      for (const side of [-1, 1]) {
        cx.strokeStyle = side > 0 ? css('--text', '#e7eaf0') : css('--muted', '#9aa3b2');
        cx.lineWidth = side > 0 ? 2 : 1.2;
        cx.beginPath();
        for (let i = 0; i <= 160; i++) {
          const u = i / 160;
          const x = v.cx0 + side * (f(u) + halfLine()) * v.s;
          const y = v.Y(u * top);
          i ? cx.lineTo(x, y) : cx.moveTo(x, y);
        }
        cx.stroke();
      }
      cx.setLineDash([3, 3]);
      cx.strokeStyle = css('--muted', '#9aa3b2');
      cx.beginPath();
      [...v.rows].sort((a, b) => a[0] - b[0]).forEach((r, i) => {
        const [x, y] = v.toPx(r);
        i ? cx.lineTo(x, y) : cx.moveTo(x, y);
      });
      cx.stroke();
      cx.setLineDash([]);
      v.rows.forEach((r, i) => {
        const [x, y] = v.toPx(r);
        dot(cx, x, y, i === sel, !!r[2]);
      });
      cx.fillStyle = css('--muted', '#9aa3b2');
      cx.font = '11px system-ui, sans-serif';
      cx.fillText(`Ø ${Math.round((maxRadius(v.rows) + halfLine()) * 2)} · ${Math.round(top)} mm`, 6, 14);
    },
  });

  // Handles: add (in the widest gap), remove (a middle one, or the selected), even out (corners stay), corner.
  const f = () => curveFn(rows);
  const btn = (text, onClick) => {
    const b = el('button', { className: 'btn small', type: 'button', text });
    b.addEventListener('click', onClick);
    return b;
  };
  const addHandle = () => {
    const s = [...rows].sort((a, b) => a[0] - b[0]);
    let gi = 0;
    let gw = 0;
    for (let i = 0; i < s.length - 1; i++) if (s[i + 1][0] - s[i][0] > gw) [gw, gi] = [s[i + 1][0] - s[i][0], i];
    const u = (s[gi][0] + s[gi + 1][0]) / 2;
    setRows([...s, [r6(u), r6(f()(u))]].sort((a, b) => a[0] - b[0]), 'final');
    ed.draw();
  };
  const removeHandle = () => {
    if (rows.length <= 2) return;
    const s = [...rows].sort((a, b) => a[0] - b[0]);
    const i = sel > 0 && sel < rows.length - 1 ? s.indexOf(rows[sel]) : Math.floor(s.length / 2);
    if (i <= 0 || i >= s.length - 1) return;
    s.splice(i, 1);
    sel = -1;
    setRows(s, 'final');
    sync();
    ed.draw();
  };
  const evenOut = () => {
    const g = f();
    const s = [...rows].sort((a, b) => a[0] - b[0]);
    const out = [];
    let i = 0;
    while (i < s.length - 1) {
      let j = i + 1;
      while (j < s.length - 1 && !s[j][2]) j++;
      const n = j - i;
      for (let k = 0; k < n; k++) {
        const u = s[i][0] + ((s[j][0] - s[i][0]) * k) / n;
        out.push(k === 0 ? [...s[i]] : [r6(u), r6(g(u))]);
      }
      i = j;
    }
    out.push([...s[s.length - 1]]);
    sel = -1;
    setRows(out, 'final');
    ed.draw();
  };
  const corner = () => {
    if (sel < 0 || !rows[sel]) return;
    const next = rows.map((r) => [...r]);
    next[sel] = next[sel][2] ? [next[sel][0], next[sel][1]] : [next[sel][0], next[sel][1], 1];
    setRows(next, 'final');
    ed.draw();
  };

  // Presets, the globe (its openings as % of the widest diameter, as it hangs).
  const applyGlobe = () => {
    const R = maxRadius(rows);
    const g = globe(R, globeOpen.top / 100, globeOpen.bottom / 100);
    globeOn = true;
    sel = -1;
    change('height', g.height, 'preview');
    setRows(g.rows, 'final');
    sync();
    ed.draw();
  };
  const presets = el('div', { className: 'petal-buttons' }, [
    btn('Globe', applyGlobe),
    ...Object.keys(SHAPES).map((name) =>
      btn(name, () => {
        globeOn = false;
        sel = -1;
        setRows(/** @type {number[][]} */ (presetRows(name, maxRadius(rows), rows.length)), 'final');
        sync();
        ed.draw();
      }),
    ),
  ]);

  const diam = numberBox('Widest Ø (outside)', 'mm', () => Math.round((maxRadius(rows) + halfLine()) * 2), (v) => {
    const k = (v / 2 - halfLine()) / Math.max(1, maxRadius(rows));
    if (!(k > 0)) return;
    if (globeOn) {
      const g = globe(v / 2 - halfLine(), globeOpen.top / 100, globeOpen.bottom / 100);
      change('height', g.height, 'preview');
      setRows(g.rows, 'final');
    } else setRows(rows.map((r) => (r[2] ? [r[0], r6(r[1] * k), 1] : [r[0], r6(r[1] * k)])), 'final');
    ed.draw();
  }, { min: 20, max: 1000, step: 1 });
  const gTop = numberBox('Globe top opening', '% of Ø', () => globeOpen.top, (v) => {
    globeOpen.top = Math.min(100, Math.max(5, v));
    applyGlobe();
  }, { min: 5, max: 100, step: 1 });
  const gBot = numberBox('Globe bottom opening', '% of Ø', () => globeOpen.bottom, (v) => {
    globeOpen.bottom = Math.min(100, Math.max(5, v));
    applyGlobe();
  }, { min: 5, max: 100, step: 1 });
  const hD = numberBox('Handle Ø (outside)', 'mm', () => (rows[sel] ? r6((rows[sel][1] + halfLine()) * 2) : ''), (v) => {
    if (!rows[sel]) return;
    const next = rows.map((r) => [...r]);
    next[sel][1] = r6(Math.max(5, v / 2 - halfLine()));
    setRows(next, 'final');
    ed.draw();
  }, { min: 10, max: 1000, step: 0.5 });
  const hZ = numberBox('Handle height', 'mm', () => (rows[sel] ? r6(rows[sel][0] * H()) : ''), (v) => {
    if (!rows[sel]) return;
    const next = rows.map((r) => [...r]);
    const us = next.map((r) => r[0]);
    const u = next[sel][0];
    if (u === Math.min(...us) || u === Math.max(...us)) return;
    const others = next.filter((_, i) => i !== sel).map((r) => r[0]);
    const lo = Math.max(0, ...others.filter((x) => x < u));
    const hi = Math.min(1, ...others.filter((x) => x > u));
    next[sel][0] = r6(Math.min(hi - 0.01, Math.max(lo + 0.01, v / H())));
    setRows(next, 'final');
    ed.draw();
  }, { min: 0, step: 0.5 });
  const cornerBtn = btn('Corner ⟷ smooth', corner);
  const sync = () => {
    diam.sync();
    gTop.wrap.hidden = gBot.wrap.hidden = !globeOn;
    gTop.sync();
    gBot.sync();
    const has = !!rows[sel];
    hD.wrap.hidden = hZ.wrap.hidden = !has;
    cornerBtn.disabled = !has;
    hD.sync();
    hZ.sync();
  };
  redraws.add(() => {
    const cur = val('profile');
    if (Array.isArray(cur)) rows = cur.map((r) => [...r]);
    if (sel >= rows.length) sel = -1;
    ed.draw();
    sync();
  });
  sync();
  return el('div', { className: 'setting list petal-editor' }, [
    el('label', { text: p.label.split(':')[0] || 'Shape' }),
    ed.canvas,
    el('div', { className: 'petal-buttons' }, [btn('+ handle', addHandle), btn('− handle', removeHandle), btn('Even out', evenOut), cornerBtn]),
    presets,
    el('div', { className: 'petal-fields' }, [diam.wrap, gTop.wrap, gBot.wrap, hD.wrap, hZ.wrap]),
  ]);
}

/** The wings' width along the wing zone (0 at its start, 1 at the top). */
function wingEditor(p, value, change, { num, val }) {
  let rows = /** @type {number[][]} */ (value.map((r) => [...r]));
  const ed = handleCanvas({
    height: 180,
    rows: () => rows,
    setRows: (next, q) => {
      rows = next;
      change('wing_curve', next, q);
    },
    clampX: (l) => Math.min(1, Math.max(0, l)),
    view: (w, h) => {
      const pad = 14;
      const W = w - 2 * pad;
      const Hh = h - 2 * pad;
      return { pad, W, Hh, toPx: (r) => [pad + r[1] * W, h - pad - r[0] * Hh], toRow: (x, y) => [(h - pad - y) / Hh, (x - pad) / W] };
    },
    draw: (cx, v, w, h) => {
      cx.strokeStyle = css('--border', '#2a2f3a');
      cx.lineWidth = 1;
      for (let i = 0; i <= 4; i++) {
        const x = v.pad + (v.W * i) / 4;
        cx.beginPath();
        cx.moveTo(x, v.pad);
        cx.lineTo(x, h - v.pad);
        cx.stroke();
      }
      cx.fillStyle = css('--muted', '#9aa3b2');
      cx.font = '11px system-ui, sans-serif';
      cx.fillText('top', v.pad + 3, v.pad + 10);
      cx.fillText(`${num('wing_zone', 0)} mm below`, v.pad + 3, h - v.pad - 3);
      cx.fillText('width →', w - 54, h - 3);
      const f = curveFn(v.rows);
      cx.strokeStyle = css('--text', '#e7eaf0');
      cx.lineWidth = 1.6;
      cx.beginPath();
      for (let i = 0; i <= 80; i++) {
        const [x, y] = v.toPx([i / 80, f(i / 80)]);
        i ? cx.lineTo(x, y) : cx.moveTo(x, y);
      }
      cx.stroke();
      v.rows.forEach((r) => {
        const [x, y] = v.toPx(r);
        dot(cx, x, y, false, false);
      });
    },
  });
  redraws.add(() => {
    const cur = val('wing_curve');
    if (Array.isArray(cur)) rows = cur.map((r) => [...r]);
    ed.draw();
  });
  return el('div', { className: 'setting list petal-editor' }, [el('label', { text: 'Wing curve: width along the wing zone' }), ed.canvas]);
}

/** The wings' way in to the socket: true scale, red where steeper than the max overhang. */
function pathEditor(p, value, change, { num, halfLine, socketD, val }) {
  let rows = /** @type {number[][]} */ (value.map((r) => [...r]));
  // From the grip (the wings' inner face on the barrel) out to the wall where the path starts.
  const span = () => {
    const prof = val('profile');
    const H = num('height', 200);
    const zStart = H - num('hide', 35) - num('grip', 25) - num('path_len', 80);
    const R0 = curveFn(Array.isArray(prof) ? prof : [[0, 52.5], [1, 52.5]])(Math.max(0, zStart) / H);
    const line = num('line', 5);
    const wline = num('wall_line', 0) > 0 ? num('wall_line', 5) : line;
    const rGrip = socketD() / 2 - num('engagement', 1) + line / 2;
    const wallRi = R0 - 2 * wline - num('wall_gap', 0) - num('pin_gap', 0);
    return Math.max(5, wallRi - rGrip);
  };
  const ed = handleCanvas({
    height: 200,
    rows: () => rows,
    setRows: (next, q) => {
      rows = next;
      change('path', next, q);
    },
    clampX: (wv) => Math.min(1, Math.max(0, wv)),
    view: (w, h) => {
      const pad = 16;
      const sp = span();
      const len = num('path_len', 80);
      const s = Math.min((w - 2 * pad) / sp, (h - 2 * pad) / len);
      const W = sp * s;
      const Hh = len * s;
      const x0 = (w - W) / 2;
      const y0 = (h - Hh) / 2;
      return { x0, y0, W, Hh, sp, len, toPx: (r) => [x0 + r[1] * W, y0 + r[0] * Hh], toRow: (x, y) => [(y - y0) / Hh, (x - x0) / W] };
    },
    draw: (cx, v, w, h) => {
      cx.strokeStyle = css('--border', '#2a2f3a');
      cx.lineWidth = 1;
      cx.strokeRect(v.x0, v.y0, v.W, v.Hh);
      cx.fillStyle = css('--muted', '#9aa3b2');
      cx.font = '11px system-ui, sans-serif';
      cx.fillText('socket', v.x0 + 3, v.y0 + 11);
      cx.fillText('wall', v.x0 + v.W - 24, v.y0 + v.Hh - 3);
      cx.fillText(`${Math.round(v.sp)} × ${v.len} mm, true scale`, 6, h - 4);
      const f = curveFn(v.rows);
      const tanM = Math.tan((num('max_overhang', 45) * Math.PI) / 180);
      const n = 120;
      for (let i = 0; i < n; i++) {
        const u0 = i / n;
        const u1 = (i + 1) / n;
        const steep = Math.abs(f(u1) - f(u0)) * v.sp > (u1 - u0) * v.len * tanM + 1e-6;
        const [ax, ay] = v.toPx([u0, f(u0)]);
        const [bx, by] = v.toPx([u1, f(u1)]);
        cx.strokeStyle = steep ? css('--danger', '#ff6b6b') : css('--text', '#e7eaf0');
        cx.lineWidth = 1.8;
        cx.beginPath();
        cx.moveTo(ax, ay);
        cx.lineTo(bx, by);
        cx.stroke();
      }
      v.rows.forEach((r) => {
        const [x, y] = v.toPx(r);
        dot(cx, x, y, false, false);
      });
    },
  });
  const presets = {
    Straight: [[0, 0], [0.5, 0.5], [1, 1]],
    Round: Array.from({ length: 7 }, (_, i) => [r6(i / 6), r6(Math.sin((i / 6) * (Math.PI / 2)))]),
    Bowl: Array.from({ length: 7 }, (_, i) => [r6(i / 6), r6(1 - Math.cos((i / 6) * (Math.PI / 2)))]),
    'S-curve': Array.from({ length: 7 }, (_, i) => [r6(i / 6), r6(0.5 - 0.5 * Math.cos((i / 6) * Math.PI))]),
  };
  const buttons = el(
    'div',
    { className: 'petal-buttons' },
    Object.entries(presets).map(([name, r]) => {
      const b = el('button', { className: 'btn small', type: 'button', text: name });
      b.addEventListener('click', () => {
        rows = r.map((x) => [...x]);
        change('path', rows, 'final');
        ed.draw();
      });
      return b;
    }),
  );
  redraws.add(() => {
    const cur = val('path');
    if (Array.isArray(cur)) rows = cur.map((r) => [...r]);
    ed.draw();
  });
  return el('div', { className: 'setting list petal-editor' }, [el('label', { text: 'Wing path: socket ← → wall' }), ed.canvas, buttons]);
}
