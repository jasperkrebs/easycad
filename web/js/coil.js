// The Coil's own editors in its settings window: the Coil Sketcher's way of drawing the lamp, and
// its physics (docs/coil.md, "Editors"). They edit exactly the template's settings, through the
// same change as every other setting, so the recipe text stays the source of truth:
// - inside / outside: the two sides of the bend, drawn as one silhouette (inside on the right),
//   stretched sideways or true to shape, with zoom (wheel, pinch) and pan; handles (drag, snapped
//   to 0.5 mm, finer zoomed in; double-click to add or remove), each smooth, a corner or with its
//   own tangent arms (table_graph's rows), joined or split; the sides linked or separate, the
//   stem's outside Ø, the selected handle and its tangent in mm and degrees; walls leaning past
//   the limit in red; the released band drawn over it, its edges and the band itself draggable
//   (release_from, release_to);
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
  // Every number kept: a row's third on says how the curve passes it (table_graph).
  const out = rows.map((r) => r.map(Number)).sort((a, b) => a[0] - b[0]);
  return out.length ? out : [[0, 30]];
}

/**
 * The physics' settings (coil-physics.js) from the Coil project's settings: the same shape the
 * engine prints (its smooth curve, level at both ends) and the same band.
 * @param {(name: string) => any} val a setting's current value
 */
export function coilSettings(val) {
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  const prof = (name) => rowsOf(val(name)).map((row) => ({ u: row[0], r: row[1], row }));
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

/** The steepest a wall may lean (from upright, either way) before the editor marks it red. */
const MAX_LEAN = 55;

/** A row's kind: 0 smooth, 1 corner, 2 its own tangents (table_graph). @param {number[]} row */
const kindOf = (row) => (row[2] === 1 || row[2] === 2 ? row[2] : 0);

/** The two sides and the band, with handles, zoom, and each handle's own kind. */
function shapeEditor(p, change, { val, num, isLamp }) {
  const sides = { inside: rowsOf(val('inside')), outside: rowsOf(val('outside')) };
  let linked = JSON.stringify(sides.inside) === JSON.stringify(sides.outside);
  /** @type {{ side: 'inside' | 'outside', i: number } | null} */
  let sel = null;
  /** The selected tangent's arms move on their own (its slopes differ, or were split here). */
  let broken = false;
  /** @type {any} what the pointer is dragging */
  let drag = null;
  let moved = false;
  /** Band edges while dragging (local until letting go). */
  let band = null;
  // The view: stretched sideways (the radius fills the width) or true to shape; zoom and the
  // point (signed radius, height in mm) at the canvas's centre.
  let stretch = true;
  let zoom = 1;
  let centre = null;
  /** @type {Map<number, { x: number, y: number }>} pointers down, for pinching */
  const pointers = new Map();
  let pinch = null;

  const H = () => num('height', 700);
  const half = () => num('line', 5) / 2;
  const from = () => (band ? band.from : num('release_from', 0));
  const to = () => (band ? band.to : num('release_to', 0));
  const graphs = () => ({ inside: CoilCore.tableGraph(sides.inside), outside: CoilCore.tableGraph(sides.outside) });

  const setSide = (side, rows, quality) => {
    sides[side] = rows;
    if (linked) sides[side === 'inside' ? 'outside' : 'inside'] = rows.map((r) => [...r]);
    change('inside', sides.inside.map((r) => [...r]), quality);
    change('outside', sides.outside.map((r) => [...r]), quality);
  };

  const view = (w, h) => {
    const pad = 16;
    const rmax = Math.max(20, ...sides.inside.map((r) => r[1]), ...sides.outside.map((r) => r[1])) + half();
    const fitY = (h - 2 * pad) / H();
    const fitX = (w / 2 - pad) / (rmax * 1.1);
    const sy = (stretch ? fitY : Math.min(fitX, fitY)) * zoom;
    const sx = (stretch ? fitX : Math.min(fitX, fitY)) * zoom;
    const c = centre ?? { x: 0, z: H() / 2 };
    const X = (x) => w / 2 + (x - c.x) * sx;
    const Y = (z) => h / 2 - (z - c.z) * sy;
    const sign = (side) => (side === 'inside' ? 1 : -1);
    return {
      sx,
      sy,
      w,
      h,
      X,
      Y,
      // Back from the canvas: signed radius (inside +) and height.
      world: (px, py) => ({ x: c.x + (px - w / 2) / sx, z: c.z - (py - h / 2) / sy }),
      toPx: (side, u, r) => [X(sign(side) * r), Y(u * H())],
      toRow: (side, px, py) => [(c.z - (py - h / 2) / sy) / H(), sign(side) * (c.x + (px - w / 2) / sx)],
    };
  };

  /** A point's arm ends in table units [u, r], from the graph's own handles. */
  const arms = (side, i) => {
    const g = graphs()[side].handles;
    const rows = sides[side];
    const [u, r] = rows[i];
    const out = i < rows.length - 1 ? rows[i + 1][0] - u : 0;
    const inn = i > 0 ? u - rows[i - 1][0] : 0;
    return {
      in: inn > 0 ? [u - g.aIn[i] * inn, r - g.mIn[i] * g.aIn[i] * inn] : null,
      out: out > 0 ? [u + g.aOut[i] * out, r + g.mOut[i] * g.aOut[i] * out] : null,
      g,
    };
  };

  const ed = canvas(420, (cx, w, h) => {
    const v = view(w, h);
    const text = css('--text', '#e7eaf0');
    const muted = css('--muted', '#8a93a3');
    const accent = css('--accent', '#4f9dff');
    const danger = css('--danger', '#e5484d');
    cx.font = '11px system-ui, sans-serif';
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
      cx.fillText(`${Math.round(from())}`, 4, y0 - 3);
      cx.fillText(`${Math.round(to())}`, 4, y1 + 12);
    }
    // The axis, the floor and the top.
    cx.strokeStyle = muted;
    cx.lineWidth = 1;
    cx.beginPath();
    cx.moveTo(v.X(0), v.Y(0));
    cx.lineTo(v.X(0), v.Y(H()));
    cx.moveTo(0, v.Y(0));
    cx.lineTo(w, v.Y(0));
    cx.stroke();
    const gs = graphs();
    // Each side: the bead's width, then its middle (red where it leans past the limit).
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      const rows = sides[side];
      const f = gs[side];
      const sg = side === 'inside' ? 1 : -1;
      const steps = Math.max(200, Math.round(400 * zoom));
      const pts = [];
      for (let k = 0; k <= steps; k++) pts.push([k / steps, f(k / steps)]);
      cx.strokeStyle = text;
      cx.globalAlpha = 0.16;
      cx.lineWidth = Math.max(1, 2 * half() * v.sx);
      cx.beginPath();
      pts.forEach(([u, r], k) => (k ? cx.lineTo : cx.moveTo).call(cx, v.X(sg * r), v.Y(u * H())));
      cx.stroke();
      cx.globalAlpha = 1;
      cx.lineWidth = 1.5;
      for (let k = 1; k < pts.length; k++) {
        const dz = (pts[k][0] - pts[k - 1][0]) * H();
        const lean = (Math.atan2(Math.abs(pts[k][1] - pts[k - 1][1]), dz) * 180) / Math.PI;
        cx.strokeStyle = lean > MAX_LEAN ? danger : text;
        cx.beginPath();
        cx.moveTo(v.X(sg * pts[k - 1][1]), v.Y(pts[k - 1][0] * H()));
        cx.lineTo(v.X(sg * pts[k][1]), v.Y(pts[k][0] * H()));
        cx.stroke();
      }
      // The selected point's arms.
      if (sel && sel.side === side && kindOf(rows[sel.i]) === 2) {
        const a = arms(side, sel.i);
        const [px, py] = v.toPx(side, rows[sel.i][0], rows[sel.i][1]);
        cx.strokeStyle = accent;
        cx.lineWidth = 1;
        for (const end of [a.in, a.out]) {
          if (!end) continue;
          const [ex, ey] = v.toPx(side, end[0], end[1]);
          cx.beginPath();
          cx.moveTo(px, py);
          cx.lineTo(ex, ey);
          cx.stroke();
          cx.fillStyle = accent;
          cx.fillRect(ex - 4, ey - 4, 8, 8);
        }
      }
      rows.forEach((row, i) => {
        const [x, y] = v.toPx(side, row[0], row[1]);
        cx.fillStyle = css('--card', '#181b22');
        cx.strokeStyle = text;
        cx.lineWidth = 1.5;
        cx.beginPath();
        // Smooth: a circle; a corner: a diamond; its own tangents: a square.
        const kind = kindOf(row);
        if (kind === 1) {
          cx.moveTo(x, y - 6);
          cx.lineTo(x + 6, y);
          cx.lineTo(x, y + 6);
          cx.lineTo(x - 6, y);
          cx.closePath();
        } else if (kind === 2) cx.rect(x - 5, y - 5, 10, 10);
        else cx.arc(x, y, 5, 0, 7);
        cx.fill();
        cx.stroke();
        if (sel && sel.side === side && sel.i === i) {
          cx.beginPath();
          cx.arc(x, y, 10, 0, 7);
          cx.strokeStyle = accent;
          cx.stroke();
        }
      });
    }
    cx.fillStyle = muted;
    cx.textAlign = 'right';
    cx.fillText('inside →', w - 6, 14);
    if (zoom > 1.01 || !stretch) cx.fillText(`${stretch ? 'stretched' : 'true shape'} · ×${zoom.toFixed(1)}`, w - 6, h - 6);
    cx.textAlign = 'left';
    cx.fillText('← outside', 6, 14);
  });
  const cv = ed.cv;
  cv.style.touchAction = 'none';

  const at = (e) => {
    const b = cv.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top, v: view(b.width || 300, b.height || 420) };
  };
  /** The handle (or, for the selected tangent, an arm's end) under the pointer, if any. */
  const hit = ({ x, y, v }) => {
    if (sel && kindOf(sides[sel.side][sel.i]) === 2) {
      const a = arms(sel.side, sel.i);
      for (const end of /** @type {const} */ (['in', 'out'])) {
        if (!a[end]) continue;
        const [ex, ey] = v.toPx(sel.side, a[end][0], a[end][1]);
        if (Math.hypot(ex - x, ey - y) < 12) return { kind: 'arm', side: sel.side, i: sel.i, end };
      }
    }
    let best = null;
    let bd = 14;
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      sides[side].forEach((row, i) => {
        const [qx, qy] = v.toPx(side, row[0], row[1]);
        const d = Math.hypot(qx - x, qy - y);
        if (d < bd) {
          bd = d;
          best = { kind: 'handle', side, i };
        }
      });
    }
    return best;
  };
  // Finer snapping when zoomed in: radius and height in mm.
  const snapR = () => (zoom >= 4 ? 0.1 : 0.5);
  const snapZ = () => (zoom >= 4 ? 0.25 : 1);
  const snap = (x, step) => Math.round(x / step) * step;

  /** The selected row as a tangent row, keeping its curve (a smooth or corner point's own). */
  const asTangent = (side, i) => {
    const row = sides[side][i];
    const { g } = arms(side, i);
    return [row[0], row[1], 2, r6(g.mIn[i]), r6(g.mOut[i]), r6(g.aIn[i]), r6(g.aOut[i])];
  };

  const zoomAt = (px, py, factor, v) => {
    const before = v.world(px, py);
    zoom = Math.min(30, Math.max(1, zoom * factor));
    if (zoom === 1) {
      centre = null;
      return;
    }
    const v2 = view(v.w, v.h);
    const after = v2.world(px, py);
    const c = centre ?? { x: 0, z: H() / 2 };
    centre = { x: c.x + before.x - after.x, z: c.z + before.z - after.z };
  };

  cv.addEventListener('wheel', (e) => {
    e.preventDefault();
    const pt = at(e);
    zoomAt(pt.x, pt.y, Math.exp(-e.deltaY * 0.0015), pt.v);
    ed.paint();
  }, { passive: false });

  cv.addEventListener('pointerdown', (e) => {
    cv.setPointerCapture(e.pointerId);
    const pt = at(e);
    pointers.set(e.pointerId, { x: pt.x, y: pt.y });
    if (pointers.size === 2) {
      // Two fingers: pinch to zoom, move to pan; whatever one finger began is dropped.
      const [a, b] = [...pointers.values()];
      pinch = { d: Math.hypot(a.x - b.x, a.y - b.y), m: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } };
      if (drag && moved && (drag.kind === 'handle' || drag.kind === 'arm')) setSide(drag.side, sides[drag.side], 'final');
      drag = null;
      band = null;
      return;
    }
    const h = hit(pt);
    moved = false;
    drag = null;
    if (h?.kind === 'arm') drag = h;
    else if (h) {
      if (!sel || sel.side !== h.side || sel.i !== h.i) {
        const row = sides[h.side][h.i];
        broken = kindOf(row) === 2 && row[3] !== row[4];
      }
      sel = { side: h.side, i: h.i };
      drag = h;
    } else {
      const z = pt.v.world(pt.x, pt.y).z;
      const near = 8 / pt.v.sy;
      const f0 = num('release_from', 0);
      const t0 = num('release_to', 0);
      const edge = !isLamp() ? null : Math.abs(z - t0) < near ? 'to' : Math.abs(z - f0) < near ? 'from' : null;
      if (edge) drag = { kind: edge, z0: z, from: f0, to: t0 };
      else if (isLamp() && zoom === 1 && z > f0 && z < t0) drag = { kind: 'band', z0: z, from: f0, to: t0 };
      else if (zoom > 1) drag = { kind: 'pan', x: pt.x, y: pt.y, c: { ...(centre ?? { x: 0, z: H() / 2 }) } };
      else sel = null;
    }
    sync();
    ed.paint();
  });
  cv.addEventListener('pointermove', (e) => {
    const pt = at(e);
    if (pointers.has(e.pointerId)) pointers.set(e.pointerId, { x: pt.x, y: pt.y });
    if (pinch && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const d = Math.hypot(a.x - b.x, a.y - b.y);
      const m = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      zoomAt(m.x, m.y, d / Math.max(1, pinch.d), pt.v);
      if (zoom > 1) {
        const v2 = view(pt.v.w, pt.v.h);
        const c = centre ?? { x: 0, z: H() / 2 };
        centre = { x: c.x - (m.x - pinch.m.x) / v2.sx, z: c.z + (m.y - pinch.m.y) / v2.sy };
      }
      pinch = { d, m };
      ed.paint();
      return;
    }
    if (!drag) return;
    moved = true;
    const v = pt.v;
    if (drag.kind === 'pan') {
      centre = { x: drag.c.x - (pt.x - drag.x) / v.sx, z: drag.c.z + (pt.y - drag.y) / v.sy };
    } else if (drag.kind === 'handle') {
      const rows = sides[drag.side].map((r) => [...r]);
      const row = rows[drag.i];
      const [u, r] = v.toRow(drag.side, pt.x, pt.y);
      row[1] = r6(Math.min(1000, Math.max(5, snap(r, snapR()))));
      if (drag.i > 0 && drag.i < rows.length - 1) {
        const lo = rows[drag.i - 1][0];
        const hi = rows[drag.i + 1][0];
        row[0] = r6(Math.min(hi - 0.002, Math.max(lo + 0.002, snap(u * H(), snapZ()) / H())));
      }
      setSide(drag.side, rows, 'preview');
    } else if (drag.kind === 'arm') {
      const rows = sides[drag.side].map((r) => [...r]);
      const row = asTangent(drag.side, drag.i);
      const [u, r] = v.toRow(drag.side, pt.x, pt.y);
      const out = drag.end === 'out';
      const span = out ? rows[drag.i + 1][0] - row[0] : row[0] - rows[drag.i - 1][0];
      // The arm's length along height, as a share of the span; its slope from the point.
      const du = Math.max(0.02 * span, out ? u - row[0] : row[0] - u);
      const slope = r6((out ? r - row[1] : row[1] - r) / du);
      const arm = r6(Math.min(0.5, du / span));
      if (out) {
        row[4] = slope;
        row[6] = arm;
        if (!broken) row[3] = slope;
      } else {
        row[3] = slope;
        row[5] = arm;
        if (!broken) row[4] = slope;
      }
      rows[drag.i] = row;
      setSide(drag.side, rows, 'preview');
    } else {
      const z = v.world(pt.x, pt.y).z;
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
  const release = (e) => {
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinch = null;
    if (drag && moved) {
      if (drag.kind === 'handle' || drag.kind === 'arm') setSide(drag.side, sides[drag.side], 'final');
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

  /** Adds a smooth handle on a side at a height, on the curve. */
  const addAt = (side, u) => {
    const rows = sides[side].map((r) => [...r]);
    if (u <= rows[0][0] || u >= rows[rows.length - 1][0]) return;
    const f = CoilCore.tableGraph(rows);
    rows.push([r6(u), r6(f(u))]);
    rows.sort((a, b) => a[0] - b[0]);
    setSide(side, rows, 'final');
    sel = { side, i: rows.findIndex((r) => r[0] === r6(u)) };
    broken = false;
  };
  const removeSel = () => {
    if (!sel) return;
    const rows = sides[sel.side].map((r) => [...r]);
    if (sel.i === 0 || sel.i === rows.length - 1 || rows.length <= 2) return;
    rows.splice(sel.i, 1);
    setSide(sel.side, rows, 'final');
    sel = null;
  };
  cv.addEventListener('dblclick', (e) => {
    const pt = at(e);
    const h = hit(pt);
    if (h?.kind === 'handle') {
      sel = { side: h.side, i: h.i };
      removeSel();
    } else if (!h) {
      const side = pt.x >= pt.v.X(0) ? 'inside' : 'outside';
      addAt(side, pt.v.toRow(side, pt.x, pt.y)[0]);
    }
    sync();
    ed.paint();
  });

  const selected = () => (sel ? sides[sel.side][sel.i] : null);
  /** Rewrites the selected row (both sides when linked) as a final change. */
  const setSelected = (row) => {
    if (!sel) return;
    const rows = sides[sel.side].map((q) => [...q]);
    rows[sel.i] = row;
    setSide(sel.side, rows, 'final');
    sync();
    ed.paint();
  };

  // The stem: the handles from the bottom up at the bottom handle's radius, both sides.
  const stemR = () => (sides.inside[0][1] + sides.outside[0][1]) / 2;
  const stem = numberBox('Stem Ø (outside)', 'mm', () => 2 * stemR() + 2 * half(), (D) => {
    const rn = Math.max(5, D / 2 - half());
    for (const side of /** @type {const} */ (['inside', 'outside'])) {
      const r0 = sides[side][0][1];
      sides[side] = sides[side].map((r) => (Math.abs(r[1] - r0) < 0.5 ? [r[0], r6(rn), ...r.slice(2)] : r));
    }
    change('inside', sides.inside.map((r) => [...r]), 'final');
    change('outside', sides.outside.map((r) => [...r]), 'final');
    ed.paint();
  }, { min: 10, step: 0.5 });
  const hR = numberBox('Handle radius', 'mm', () => selected()?.[1] ?? 0, (r) => {
    const row = selected();
    if (row) setSelected([row[0], r6(Math.max(5, r)), ...row.slice(2)]);
  }, { min: 5, step: 0.1 });
  const hZ = numberBox('Handle height', 'mm', () => (selected()?.[0] ?? 0) * H(), (z) => {
    const row = selected();
    if (!row || !sel) return;
    const rows = sides[sel.side];
    if (sel.i === 0 || sel.i === rows.length - 1) return;
    const u = Math.min(rows[sel.i + 1][0] - 0.002, Math.max(rows[sel.i - 1][0] + 0.002, z / H()));
    setSelected([r6(u), ...row.slice(1)]);
  }, { min: 0, step: 0.5 });
  // The tangent's angle from upright (outward +), on the real shape: dr/dz = slope / height.
  const angleOf = (slope) => (Math.atan(slope / H()) * 180) / Math.PI;
  const hA = numberBox('Tangent', '°', () => angleOf(Number(selected()?.[3] ?? 0)), (deg) => {
    const row = selected();
    if (!row || !sel) return;
    const t = kindOf(row) === 2 ? [...row] : asTangent(sel.side, sel.i);
    const slope = r6(Math.tan((Math.max(-85, Math.min(85, deg)) * Math.PI) / 180) * H());
    t[3] = slope;
    t[4] = slope;
    broken = false;
    setSelected(t);
  }, { min: -85, max: 85, step: 1 });

  // The selected handle's kind.
  const kindBtns = ['Smooth', 'Corner', 'Tangents'].map((label, kind) =>
    button(label, () => {
      const row = selected();
      if (!row || !sel) return;
      if (kind === 0) setSelected([row[0], row[1]]);
      else if (kind === 1) setSelected([row[0], row[1], 1]);
      else if (kindOf(row) !== 2) {
        broken = kindOf(row) === 1;
        setSelected(asTangent(sel.side, sel.i));
      }
    }),
  );
  const breakBtn = button('', () => {
    const row = selected();
    if (!row || kindOf(row) !== 2) return;
    broken = !broken;
    // Joining them again: both sides along the slope arriving.
    if (!broken) setSelected([row[0], row[1], 2, row[3], row[3], ...row.slice(5)]);
    else sync();
  });

  const linkBtn = button('', () => {
    linked = !linked;
    if (linked) setSide('inside', sides.inside, 'final');
    sync();
    ed.paint();
  });
  const addBtn = button('+ handle', () => {
    const side = sel?.side ?? 'inside';
    const rows = sides[side];
    let u = 0.5;
    if (sel) {
      const i = Math.min(sel.i, rows.length - 2);
      u = (rows[i][0] + rows[i + 1][0]) / 2;
    } else {
      let gap = 0;
      for (let i = 0; i < rows.length - 1; i++) {
        if (rows[i + 1][0] - rows[i][0] > gap) {
          gap = rows[i + 1][0] - rows[i][0];
          u = (rows[i][0] + rows[i + 1][0]) / 2;
        }
      }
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
  const stretchBtn = button('', () => {
    stretch = !stretch;
    zoom = 1;
    centre = null;
    sync();
    ed.paint();
  });
  const fitBtn = button('Fit', () => {
    zoom = 1;
    centre = null;
    ed.paint();
  });

  const kindRow = el('div', { className: 'petal-buttons coil-kinds' }, [...kindBtns, breakBtn]);
  const sync = () => {
    linkBtn.textContent = linked ? 'Shape each side separately' : 'Same both sides';
    stretchBtn.textContent = stretch ? 'True shape' : 'Stretch';
    stem.sync();
    const row = selected();
    const has = !!row;
    hR.wrap.hidden = hZ.wrap.hidden = kindRow.hidden = !has;
    removeBtn.disabled = !has;
    const kind = row ? kindOf(row) : -1;
    kindBtns.forEach((b, k) => b.classList.toggle('on', k === kind));
    breakBtn.hidden = kind !== 2;
    breakBtn.textContent = broken ? 'Join the arms' : 'Split the arms';
    hA.wrap.hidden = kind !== 2 || broken;
    hR.sync();
    hZ.sync();
    hA.sync();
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
    el('div', { className: 'petal-buttons' }, [addBtn, removeBtn, linkBtn, stretchBtn, fitBtn]),
    kindRow,
    el('div', { className: 'petal-fields' }, [stem.wrap, hR.wrap, hZ.wrap, hA.wrap]),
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
