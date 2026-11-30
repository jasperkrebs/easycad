// The Coil's own editors in its settings window: the Coil Sketcher's way of drawing the lamp, and
// its physics (docs/coil.md, "Editors"). They edit exactly the template's settings, through the
// same change as every other setting, so the recipe text stays the source of truth:
// - inside / outside: the two sides of the bend, drawn as one silhouette (inside on the right),
//   with handles (drag, double-click to add or remove), the sides linked or separate, the stem's
//   outside Ø and the selected handle in mm; the released band drawn over it, its edges and the
//   band itself draggable (release_from, release_to);
// - mount: the usual choice, and under it the coil as it settles once released (standing and
//   tipping, or hanging from its cords), from coil-physics.js, with its readouts.
// The physics only previews: it never changes the G-code. While a handle moves the engine runs at
// preview quality; letting go is one final change.

import { el } from './dom.js';
import { settingRow } from './settings.js';
import { CoilCore, pushTo } from './coil-physics.js';

/** The template's project name. */
export const COIL_PROJECTS = ['Coil'];

/** Whether an engine result is a Coil. @param {{ project?: string | null }} result */
export const isCoilProject = (result) => COIL_PROJECTS.includes(String(result?.project ?? ''));

/** Redraws of the editors on screen (they read the other settings live). */
const redraws = new Set();

/** Redraws every Coil editor: after each engine run, so the band, scale and physics follow. */
export function coilRedraw() {
  for (const f of redraws) f();
}

const r6 = (x) => Math.round(x * 1e6) / 1e6;
const css = (name, fallback) => getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;

/** Rows [u, r] of a list setting, sorted by height, finite only. @param {any} v */
export function rowsOf(v) {
  const rows = Array.isArray(v) ? v.filter((r) => Array.isArray(r) && Number.isFinite(Number(r[0])) && Number.isFinite(Number(r[1]))) : [];
  const out = rows.map((r) => [Number(r[0]), Number(r[1])]).sort((a, b) => a[0] - b[0]);
  return out.length ? out : [[0, 30]];
}

/**
 * The physics' settings (coil-physics.js) from the Coil project's settings: the same shape the
 * engine prints (its smooth curve, level at both ends) and the same band.
 * @param {(name: string) => any} val a setting's current value
 */
export function coilSettings(val) {
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  const prof = (name) => rowsOf(val(name)).map(([u, r]) => ({ u, r }));
  const hang = String(val('mount')) === 'hang';
  const lightG = num('light_weight', 0);
  return {
    H: num('height', 700),
    scale: 1,
    profile: prof('inside'),
    profile2: prof('outside'),
    levelEnds: true,
    tipDir: num('bend_dir', 0),
    relFrom: num('release_from', 0),
    relTo: num('release_to', 0),
    hinge: false,
    hingeW: 40,
    maxOver: 55,
    bead: num('line', 5),
    lh: num('layer', 2.5),
    density: num('density', 1.25),
    E: Math.max(1, num('stiffness', 16600)),
    mount: hang ? 'hang' : 'stand',
    push: num('push', 160),
    ballast: hang ? 0 : num('ballast', 0),
    span: num('cord_spacing', 260),
    hangZ: num('hang_height', 1700),
    cordLen: num('cord_length', 600),
    holdEnds: String(val('hold')) === 'rigid fitting' ? 'rigid' : 'cord',
    fitAngle: num('fit_angle', 0),
    lightMode: hang && lightG > 0 ? 'ends' : 'none',
    endG: lightG,
    endIn: num('light_depth', 30),
    light: 0,
  };
}

/**
 * The Coil's editors, by setting name, for renderSettings' `custom` option.
 * @param {any[]} params the engine's ParamInfo list
 * @param {Record<string, any>} values the current values (read live)
 */
export function coilEditors(params, values) {
  redraws.clear();
  const val = (name) => values[name] ?? params.find((q) => q.name === name)?.value;
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  const isLamp = () => String(val('piece') ?? 'lamp') === 'lamp';
  return {
    inside: (p, value, change) => shapeEditor(p, change, { val, num, isLamp }),
    // Drawn together with the inside, in one editor.
    outside: () => el('div', { style: 'display:none' }),
    release_from: (p, value, change) => syncedRow(p, value, change, val),
    release_to: (p, value, change) => syncedRow(p, value, change, val),
    mount: (p, value, change) => physicsView(p, value, change, { val, isLamp }),
  };
}

/** A setting's usual row, kept in step when an editor changes the setting (the band's edges). */
function syncedRow(p, value, change, val) {
  const row = settingRow(p, value, change);
  redraws.add(() => {
    const v = val(p.name);
    for (const input of row.querySelectorAll('input')) {
      if (document.activeElement !== input && input.value !== String(v)) input.value = String(v);
    }
  });
  return row;
}

/** A small labelled number field (mm) for the editor's own numbers. */
function numberBox(label, unit, get, set, attrs = {}) {
  const input = /** @type {HTMLInputElement} */ (el('input', { type: 'number', className: 'petal-num', ...attrs }));
  const wrap = el('label', { className: 'petal-field' }, [el('span', { text: label }), input, el('span', { className: 'unit', text: unit })]);
  input.addEventListener('change', () => {
    const v = Number(input.value);
    if (Number.isFinite(v)) set(v);
  });
  return {
    wrap,
    sync: () => {
      if (document.activeElement !== input) input.value = String(Math.round(get() * 10) / 10);
    },
  };
}

const button = (text, onClick) => {
  const b = /** @type {HTMLButtonElement} */ (el('button', { className: 'btn', type: 'button', text }));
  b.addEventListener('click', onClick);
  return b;
};

/** A canvas that keeps its pixels sharp and its size from CSS. */
function canvas(height, draw) {
  const cv = /** @type {HTMLCanvasElement} */ (el('canvas', { className: 'petal-canvas' }));
  cv.style.height = `${height}px`;
  const cx = /** @type {CanvasRenderingContext2D} */ (cv.getContext('2d'));
  const paint = () => {
    const r = cv.getBoundingClientRect();
    if (!r.width) return;
    const d = window.devicePixelRatio || 1;
    cv.width = Math.round(r.width * d);
    cv.height = Math.round(r.height * d);
    cx.setTransform(d, 0, 0, d, 0, 0);
    cx.clearRect(0, 0, r.width, r.height);
    draw(cx, r.width, r.height);
  };
  new ResizeObserver(paint).observe(cv);
  return { cv, paint };
}

// ---- The shape: both sides of the bend and the released band

/** The two sides and the band, with handles. */
function shapeEditor(p, change, { val, num, isLamp }) {
  const sides = { inside: rowsOf(val('inside')), outside: rowsOf(val('outside')) };
  let linked = JSON.stringify(sides.inside) === JSON.stringify(sides.outside);
  /** @type {{ side: 'inside' | 'outside', i: number } | null} */
  let sel = null;
  /** @type {null | { kind: 'handle', side: 'inside' | 'outside', i: number } | { kind: 'from' | 'to' | 'band', z0: number, from: number, to: number }} */
  let drag = null;
  let moved = false;
  /** Band edges while dragging (local until letting go). */
  let band = null;

  const H = () => num('height', 700);
  const half = () => num('line', 5) / 2;
  const from = () => (band ? band.from : num('release_from', 0));
  const to = () => (band ? band.to : num('release_to', 0));

  const setSide = (side, rows, quality) => {
    sides[side] = rows;
    if (linked) sides[side === 'inside' ? 'outside' : 'inside'] = rows.map((r) => [...r]);
    change('inside', sides.inside.map((r) => [...r]), quality);
    change('outside', sides.outside.map((r) => [...r]), quality);
  };

  const view = (w, h) => {
    const pad = 14;
    const rmax = Math.max(40, ...sides.inside.map((r) => r[1]), ...sides.outside.map((r) => r[1])) + half();
    const s = Math.min((w / 2 - pad) / (rmax * 1.1), (h - 2 * pad) / H());
    const cx0 = w / 2;
    const oy = h - pad;
    const sign = (side) => (side === 'inside' ? 1 : -1);
    return {
      s,
      cx0,
      oy,
      Y: (z) => oy - z * s,
      toPx: (side, row) => [cx0 + sign(side) * row[1] * s, oy - row[0] * H() * s],
      toRow: (side, x, y) => [(oy - y) / s / H(), (sign(side) * (x - cx0)) / s],
    };
  };

  const ed = canvas(340, (cx, w, h) => {
    const v = view(w, h);
    const text = css('--text', '#e7eaf0');
    const muted = css('--muted', '#8a93a3');
    const accent = css('--accent', '#4f9dff');
    // The released band (the lamp only): shaded, its edges dashed.
    if (isLamp()) {
      const y1 = v.Y(Math.min(H(), to()));
      const y0 = v.Y(Math.max(0, from()));
      cx.fillStyle = accent;
      cx.globalAlpha = 0.14;
      cx.fillRect(0, y1, w, y0 - y1);
      cx.globalAlpha = 1;
      cx.setLineDash([5, 4]);
      cx.strokeStyle = accent;
      cx.lineWidth = 1;
      for (const y of [y0, y1]) {
        cx.beginPath();
        cx.moveTo(0, y);
        cx.lineTo(w, y);
        cx.stroke();
      }
      cx.setLineDash([]);
      cx.fillStyle = accent;
      cx.font = '11px system-ui, sans-serif';
      cx.fillText(`${Math.round(from())}`, 4, y0 - 3);
      cx.fillText(`${Math.round(to())}`, 4, y1 + 12);
    }
    // The axis and the floor.
    cx.strokeStyle = muted;
    cx.lineWidth = 1;
    cx.beginPath();
    cx.moveTo(v.cx0, v.Y(0));
    cx.lineTo(v.cx0, v.Y(H()));
    cx.moveTo(0, v.Y(0));
    cx.lineTo(w, v.Y(0));
    cx.stroke();
    // Each side: the bead's width, then its middle, from the engine's smooth curve.
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      const rows = sides[side];
      const f = CoilCore.levelSpline(rows.map((r) => r[0]), rows.map((r) => r[1]));
      const sg = side === 'inside' ? 1 : -1;
      const line = (dr) => {
        cx.beginPath();
        for (let k = 0; k <= 120; k++) {
          const u = k / 120;
          const x = v.cx0 + sg * (f(u) + dr) * v.s;
          const y = v.Y(u * H());
          if (k) cx.lineTo(x, y);
          else cx.moveTo(x, y);
        }
      };
      cx.strokeStyle = text;
      cx.globalAlpha = 0.18;
      cx.lineWidth = Math.max(1, 2 * half() * v.s);
      line(0);
      cx.stroke();
      cx.globalAlpha = 1;
      cx.lineWidth = 1.5;
      line(0);
      cx.stroke();
      rows.forEach((row, i) => {
        const [x, y] = v.toPx(side, row);
        cx.beginPath();
        cx.arc(x, y, 5, 0, 7);
        cx.fillStyle = css('--card', '#181b22');
        cx.fill();
        cx.strokeStyle = text;
        cx.stroke();
        if (sel && sel.side === side && sel.i === i) {
          cx.beginPath();
          cx.arc(x, y, 9, 0, 7);
          cx.strokeStyle = accent;
          cx.stroke();
        }
      });
    }
    cx.fillStyle = muted;
    cx.font = '11px system-ui, sans-serif';
    cx.textAlign = 'right';
    cx.fillText('inside →', w - 6, 14);
    cx.textAlign = 'left';
    cx.fillText('← outside', 6, 14);
  });
  const cv = ed.cv;

  const at = (e) => {
    const b = cv.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top, v: view(b.width || 300, b.height || 340) };
  };
  /** The handle under the pointer, if any. */
  const hitHandle = ({ x, y, v }) => {
    let best = null;
    let bd = 13;
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      sides[side].forEach((row, i) => {
        const [qx, qy] = v.toPx(side, row);
        const d = Math.hypot(qx - x, qy - y);
        if (d < bd) {
          bd = d;
          best = { side, i };
        }
      });
    }
    return best;
  };

  cv.addEventListener('pointerdown', (e) => {
    const pt = at(e);
    const h = hitHandle(pt);
    moved = false;
    if (h) {
      sel = h;
      drag = { kind: 'handle', ...h };
    } else if (isLamp()) {
      sel = null;
      const z = (pt.v.oy - pt.y) / pt.v.s;
      const near = 8 / pt.v.s;
      const f0 = num('release_from', 0);
      const t0 = num('release_to', 0);
      const kind = Math.abs(z - t0) < near ? 'to' : Math.abs(z - f0) < near ? 'from' : z > f0 && z < t0 ? 'band' : null;
      if (kind) drag = { kind, z0: z, from: f0, to: t0 };
    } else {
      sel = null;
    }
    if (drag) cv.setPointerCapture(e.pointerId);
    sync();
    ed.paint();
  });
  cv.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const pt = at(e);
    moved = true;
    if (drag.kind === 'handle') {
      const rows = sides[drag.side].map((r) => [...r]);
      const row = rows[drag.i];
      const [u, r] = pt.v.toRow(drag.side, pt.x, pt.y);
      row[1] = r6(Math.min(1000, Math.max(5, r)));
      const us = rows.map((q) => q[0]);
      if (row[0] !== Math.min(...us) && row[0] !== Math.max(...us)) {
        const others = rows.filter((q) => q !== row).map((q) => q[0]);
        const below = Math.max(0, ...others.filter((q) => q < row[0]));
        const above = Math.min(1, ...others.filter((q) => q > row[0]));
        row[0] = r6(Math.min(above - 0.005, Math.max(below + 0.005, u)));
      }
      setSide(drag.side, rows, 'preview');
    } else {
      const z = (pt.v.oy - pt.y) / pt.v.s;
      const top = H();
      let f = drag.from;
      let t = drag.to;
      if (drag.kind === 'from') f = Math.min(t, z);
      else if (drag.kind === 'to') t = Math.max(f, z);
      else {
        const dz = Math.max(-f, Math.min(top - t, z - drag.z0));
        f += dz;
        t += dz;
      }
      band = { from: Math.round(Math.max(0, Math.min(top, f))), to: Math.round(Math.max(0, Math.min(top, t))) };
      if (drag.kind !== 'to') change('release_from', band.from, 'preview');
      if (drag.kind !== 'from') change('release_to', band.to, 'preview');
    }
    sync();
    ed.paint();
  });
  const release = () => {
    if (drag && moved) {
      if (drag.kind === 'handle') setSide(drag.side, sides[drag.side], 'final');
      else if (band) {
        if (drag.kind !== 'to') change('release_from', band.from, 'final');
        if (drag.kind !== 'from') change('release_to', band.to, 'final');
      }
    }
    drag = null;
    band = null;
    ed.paint();
  };
  cv.addEventListener('pointerup', release);
  cv.addEventListener('pointercancel', release);

  /** Adds a handle on a side at a height, at the curve's own radius there. */
  const addAt = (side, u) => {
    const rows = sides[side].map((r) => [...r]);
    const us = rows.map((r) => r[0]);
    if (u <= Math.min(...us) || u >= Math.max(...us)) return;
    const f = CoilCore.levelSpline(rows.map((r) => r[0]), rows.map((r) => r[1]));
    rows.push([r6(u), r6(f(u))]);
    rows.sort((a, b) => a[0] - b[0]);
    setSide(side, rows, 'final');
    sel = { side, i: rows.findIndex((r) => r[0] === r6(u)) };
  };
  const removeSel = () => {
    if (!sel) return;
    const rows = sides[sel.side].map((r) => [...r]);
    const us = rows.map((r) => r[0]);
    const u = rows[sel.i]?.[0];
    if (u == null || u === Math.min(...us) || u === Math.max(...us) || rows.length <= 2) return;
    rows.splice(sel.i, 1);
    setSide(sel.side, rows, 'final');
    sel = null;
  };
  cv.addEventListener('dblclick', (e) => {
    const pt = at(e);
    const h = hitHandle(pt);
    if (h) {
      sel = h;
      removeSel();
    } else {
      const side = pt.x >= pt.v.cx0 ? 'inside' : 'outside';
      addAt(side, pt.v.toRow(side, pt.x, pt.y)[0]);
    }
    sync();
    ed.paint();
  });

  // The stem: the handles from the bottom up at the bottom handle's radius, both sides.
  const stemR = () => (sides.inside[0][1] + sides.outside[0][1]) / 2;
  const stem = numberBox('Stem Ø (outside)', 'mm', () => 2 * stemR() + 2 * half(), (D) => {
    const rn = Math.max(5, D / 2 - half());
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      const r0 = sides[side][0][1];
      sides[side] = sides[side].map((r) => (Math.abs(r[1] - r0) < 0.5 ? [r[0], r6(rn)] : r));
    }
    change('inside', sides.inside.map((r) => [...r]), 'final');
    change('outside', sides.outside.map((r) => [...r]), 'final');
    ed.paint();
  }, { min: 10, step: 0.5 });
  const selected = () => (sel ? sides[sel.side][sel.i] : null);
  const hR = numberBox('Handle radius', 'mm', () => selected()?.[1] ?? 0, (r) => {
    if (!sel || !selected()) return;
    const rows = sides[sel.side].map((q) => [...q]);
    rows[sel.i][1] = r6(Math.max(5, r));
    setSide(sel.side, rows, 'final');
    ed.paint();
  }, { min: 5, step: 0.5 });
  const hZ = numberBox('Handle height', 'mm', () => (selected()?.[0] ?? 0) * H(), (z) => {
    if (!sel || !selected()) return;
    const rows = sides[sel.side].map((q) => [...q]);
    const us = rows.map((q) => q[0]);
    const u = rows[sel.i][0];
    if (u === Math.min(...us) || u === Math.max(...us)) return;
    const others = rows.filter((_, i) => i !== sel?.i).map((q) => q[0]);
    const lo = Math.max(0, ...others.filter((q) => q < u));
    const hi = Math.min(1, ...others.filter((q) => q > u));
    rows[sel.i][0] = r6(Math.min(hi - 0.005, Math.max(lo + 0.005, z / H())));
    setSide(sel.side, rows, 'final');
    ed.paint();
  }, { min: 0, step: 1 });
  const linkBtn = button('', () => {
    linked = !linked;
    if (linked) setSide('inside', sides.inside, 'final');
    sync();
    ed.paint();
  });
  const addBtn = button('+ handle', () => {
    const side = sel?.side ?? 'inside';
    const rows = sides[side];
    let gap = 0;
    let u = 0.5;
    for (let i = 0; i < rows.length - 1; i++) {
      if (rows[i + 1][0] - rows[i][0] > gap) {
        gap = rows[i + 1][0] - rows[i][0];
        u = (rows[i][0] + rows[i + 1][0]) / 2;
      }
    }
    if (sel) {
      const i = Math.min(sel.i, rows.length - 2);
      u = (rows[i][0] + rows[i + 1][0]) / 2;
    }
    addAt(side, u);
    sync();
    ed.paint();
  });
  const removeBtn = button('− handle', () => {
    removeSel();
    sync();
    ed.paint();
  });

  const sync = () => {
    linkBtn.textContent = linked ? 'Shape each side separately' : 'Same both sides';
    stem.sync();
    const has = !!selected();
    hR.wrap.hidden = hZ.wrap.hidden = !has;
    removeBtn.disabled = !has;
    hR.sync();
    hZ.sync();
  };
  redraws.add(() => {
    if (!drag) {
      sides.inside = rowsOf(val('inside'));
      sides.outside = rowsOf(val('outside'));
      if (sel && !sides[sel.side][sel.i]) sel = null;
    }
    sync();
    ed.paint();
  });
  sync();
  return el('div', { className: 'setting list petal-editor' }, [
    el('label', { text: 'Shape' }),
    cv,
    el('div', { className: 'petal-buttons' }, [addBtn, removeBtn, linkBtn]),
    el('div', { className: 'petal-fields' }, [stem.wrap, hR.wrap, hZ.wrap]),
  ]);
}

// ---- The physics: the coil as it settles once released

/** Iterations before giving up on settling (the softest pendants creep for a long time). */
const MAX_STEPS = 6000;

/** The mount's usual choice, and under it the settling coil with its readouts. */
function physicsView(p, value, change, { val, isLamp }) {
  const row = settingRow(p, value, change);
  /** @type {any} */
  let model = null;
  let shapeKey = '';
  let pushed = NaN;
  let steps = 0;
  let running = false;

  const read = el('div', { className: 'coil-readout' });
  const ed = canvas(300, (cx, w, h) => draw(cx, w, h));

  const draw = (cx, w, h) => {
    if (!model) return;
    const S = model.S;
    const hang = model.hang;
    const C = CoilCore.coil(model, 24, false);
    const phi = model.phi;
    // A side view across the bend (the cords' plane when hanging).
    const hx = (i) => (hang ? C.pts[i * 3] : C.pts[i * 3] * Math.cos(phi) + C.pts[i * 3 + 1] * Math.sin(phi));
    const extra = hang
      ? [
          [model.TA[0], model.TA[2]],
          [model.TB[0], model.TB[2]],
        ]
      : [
          [0, 0],
          [0, S.H * 0.2],
        ];
    let x0 = Infinity;
    let x1 = -Infinity;
    let z0 = Infinity;
    let z1 = -Infinity;
    for (let i = 0; i < C.n; i++) {
      const x = hx(i);
      const z = C.pts[i * 3 + 2];
      x0 = Math.min(x0, x);
      x1 = Math.max(x1, x);
      z0 = Math.min(z0, z);
      z1 = Math.max(z1, z);
    }
    for (const [x, z] of extra) {
      x0 = Math.min(x0, x);
      x1 = Math.max(x1, x);
      z0 = Math.min(z0, z);
      z1 = Math.max(z1, z);
    }
    if (!hang) z0 = Math.min(z0, 0);
    const pad = 16;
    const s = Math.min((w - 2 * pad) / Math.max(1, x1 - x0), (h - 2 * pad) / Math.max(1, z1 - z0));
    const ox = w / 2 - ((x0 + x1) / 2) * s;
    const oy = h / 2 + ((z0 + z1) / 2) * s;
    const X = (x) => ox + x * s;
    const Y = (z) => oy - z * s;
    const text = css('--text', '#e7eaf0');
    const muted = css('--muted', '#8a93a3');
    const accent = css('--accent', '#4f9dff');
    cx.strokeStyle = muted;
    cx.lineWidth = 1;
    cx.beginPath();
    if (hang) {
      // The cords (or rigid fittings) from the ceiling to each end.
      const e = (model.Ns - 1) * 3;
      const endB = model.Ns ? [model.C[e], model.C[e + 2]] : [model.B[0], model.B[2]];
      cx.moveTo(X(model.TA[0]), Y(model.TA[2]));
      cx.lineTo(X(model.A[0]), Y(model.A[2]));
      cx.moveTo(X(model.TB[0]), Y(model.TB[2]));
      cx.lineTo(X(endB[0]), Y(endB[1]));
      cx.moveTo(X(model.TA[0]) - 20, Y(model.TA[2]));
      cx.lineTo(X(model.TB[0]) + 20, Y(model.TB[2]));
    } else {
      cx.moveTo(0, Y(0));
      cx.lineTo(w, Y(0));
    }
    cx.stroke();
    // The coil: fused turns in the text colour, released ones in the accent.
    cx.lineWidth = 1;
    for (const rel of [0, 1]) {
      cx.strokeStyle = rel ? accent : text;
      cx.globalAlpha = rel ? 0.9 : 0.55;
      cx.beginPath();
      for (let i = 1; i < C.n; i++) {
        if (C.rel[i] !== rel) continue;
        cx.moveTo(X(hx(i - 1)), Y(C.pts[(i - 1) * 3 + 2]));
        cx.lineTo(X(hx(i)), Y(C.pts[i * 3 + 2]));
      }
      cx.stroke();
    }
    cx.globalAlpha = 1;
  };

  const readouts = () => {
    if (!model) return '';
    const r = CoilCore.results(model);
    const state = model.settled ? '' : steps >= MAX_STEPS ? ' · not settled' : ' · settling…';
    const kg = `${r.mass.toFixed(2)} kg`;
    if (!model.Ns) return `Nothing released · ${kg}`;
    if (!model.hang) {
      return `Tips ${r.tip.toFixed(0)}° · ${r.stands ? 'stands' : 'falls over'} · widest gap ${r.gap.toFixed(0)} mm · ${kg}${state}`;
    }
    const ends = `ends tilt ${r.tiltA.toFixed(0)}° / ${r.tiltB.toFixed(0)}°`;
    const held = model.rigid
      ? `fittings take ${r.holdA.toFixed(1)} / ${r.holdB.toFixed(1)} N·m, ${r.forceA.toFixed(1)} / ${r.forceB.toFixed(1)} N`
      : `cords ${r.tA.toFixed(1)} / ${r.tB.toFixed(1)} N${r.slack ? ' (B slack)' : ''}`;
    return `Hangs ${r.sag.toFixed(0)} mm below the cords · ${ends} · ${held} · ${kg}${state}`;
  };

  const show = () => {
    read.textContent = readouts();
    ed.paint();
  };

  const loop = () => {
    if (!ed.cv.isConnected || !model) {
      running = false;
      return;
    }
    const t0 = performance.now();
    while (!model.settled && steps < MAX_STEPS && performance.now() - t0 < 14) {
      CoilCore.iterate(model);
      steps++;
    }
    CoilCore.fkAll(model);
    show();
    if (!model.settled && steps < MAX_STEPS) requestAnimationFrame(loop);
    else running = false;
  };
  const start = () => {
    steps = 0;
    if (!running) {
      running = true;
      requestAnimationFrame(loop);
    }
  };

  /** Rebuilds the model when a setting it depends on changed (keeping its pose when it can). */
  const update = (again = false) => {
    if (!isLamp()) return;
    const S = coilSettings(val);
    const key = JSON.stringify({ ...S, push: 0 });
    const push = S.mount === 'hang' ? 180 : S.push;
    if (key === shapeKey && push === pushed && !again) return;
    const old = model;
    if (key !== shapeKey || !old) {
      model = CoilCore.makeModel(S, CoilCore.layers(S));
      const warm = old && !again && push === pushed && old.Ns === model.Ns && old.iR === model.iR && old.type.join() === model.type.join() && old.hang === model.hang;
      if (warm) {
        if (old.hang) model.rv.set(old.rv);
        model.th.set(old.th);
        model.tb.set(old.tb);
        model.ts.set(old.ts);
      } else pushTo(model, push);
    } else pushTo(model, push);
    shapeKey = key;
    pushed = push;
    CoilCore.fkAll(model);
    start();
  };

  const again = button('Settle again', () => update(true));
  redraws.add(() => {
    try {
      update();
      show();
    } catch (err) {
      read.textContent = `Physics: ${String(/** @type {any} */ (err)?.message || err)}`;
    }
  });
  // Under the choice, across the row.
  row.append(el('div', { className: 'coil-physics' }, [ed.cv, read, el('div', { className: 'petal-buttons' }, [again])]));
  return row;
}
