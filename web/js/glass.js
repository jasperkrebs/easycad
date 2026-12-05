// The Champagne glass's own editor in its settings window (docs/glass.md, "Editor"): the glass
// drawn in section inside its cylinder, with handles on the inside, as the Petal draws its shade
// (it shares petal.js's handle canvas). It edits exactly the recipe's `profile` setting through
// the same change as every other setting, so the recipe text stays the source of truth. Every
// other setting is the usual row.
// - the inside (the wings' inner ring's inside edge) from the bed to the top, both sides;
// - the bottom spiral (grey) and the drink above it (filled), with its volume;
// - red where the inside steps more than half a line a layer.

import { el } from './dom.js';
import { css, curveFn, dot, handleCanvas, numberBox } from './petal.js';

/** The template's project name. */
export const GLASS_PROJECTS = ['Champagne glass'];

/** Whether an engine result is the glass. @param {{ project?: string | null }} result */
export const isGlassProject = (result) => GLASS_PROJECTS.includes(String(result?.project ?? ''));

/** Redraws of the editor on screen (it reads the other settings live). */
const redraws = new Set();

/** Redraws the glass editor: after each engine run. */
export function glassRedraw() {
  for (const f of redraws) f();
}

const r6 = (x) => Math.round(x * 1e6) / 1e6;

/** The glasses' insides, for a 70 mm cylinder: rows [height 0..1, radius]. */
export const GLASSES = {
  Flute: [[0, 6], [0.15, 12], [0.5, 22], [0.85, 26.5], [1, 26]],
  Tulip: [[0, 8], [0.2, 20], [0.55, 28], [0.85, 27], [1, 24]],
  Coupe: [[0, 4], [0.1, 18], [0.3, 28], [0.6, 30], [1, 30]],
  Straight: [[0, 26], [1, 26]],
};

/**
 * A glass's rows for a cylinder of this diameter (radii scaled from 70 mm), within what the
 * engine allows: from the axis to the two rings and the wall inside the outside.
 */
export function glassRows(name, diameter, line) {
  const g = GLASSES[name];
  if (!g) return null;
  const k = diameter / 70;
  const max = maxInside(diameter, line);
  return g.map((r) => [r[0], r6(Math.min(max, Math.max(0, r[1] * k)))]);
}

/** The widest the inside may be: the wall and the two rings inside the outside. */
export const maxInside = (diameter, line) => diameter / 2 - 3 * line;

/**
 * The drink's volume from `from` mm up to the top (ml), and the most the inside moves in or out
 * in one layer (mm) with where, from the rows (as the engine reads them: radius against height
 * 0..1).
 */
export function glassNumbers(rows, height, from, layer = 0.2) {
  const f = curveFn(rows);
  let ml = 0;
  let step = 0;
  let at = 0;
  const dz = 0.25;
  for (let z = 0; z < height; z += dz) {
    const z1 = Math.min(height, z + dz);
    const a = Math.max(0, f(z / height));
    const b = Math.max(0, f(z1 / height));
    if (z1 > from) ml += (Math.PI * ((a + b) / 2) ** 2 * (z1 - Math.max(z, from))) / 1000;
    const s = (Math.abs(b - a) / (z1 - z)) * layer;
    if (s > step) [step, at] = [s, z];
  }
  return { ml, step, at };
}

/**
 * The glass's editor, by setting name, for renderSettings' `custom` option.
 * @param {any[]} params the engine's ParamInfo list
 * @param {Record<string, any>} values the current values (read live)
 */
export function glassEditors(params, values) {
  redraws.clear();
  const val = (name) => values[name] ?? params.find((q) => q.name === name)?.value;
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  return { profile: (p, value, change) => insideEditor(p, value, change, { val, num }) };
}

/** The glass in section: the cylinder, the inside with handles, the bottom and the drink, presets. */
function insideEditor(p, value, change, { val, num }) {
  let rows = /** @type {number[][]} */ (value.map((r) => [...r]));
  let sel = -1;
  const H = () => num('height', 220);
  const R = () => num('diameter', 70) / 2;
  const line = () => num('line', 0.45);
  const setRows = (next, quality) => {
    rows = next;
    change('profile', next, quality);
  };
  const ed = handleCanvas({
    height: 340,
    rows: () => rows,
    setRows: (next, q) => {
      setRows(next, q);
      sync();
    },
    clampX: (r) => Math.min(maxInside(R() * 2, line()), Math.max(0, r)),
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
      const s = Math.min((w / 2 - pad) / (R() * 1.08), (h - 2 * pad) / H());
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
    draw: (cx, v) => {
      const top = H();
      const outer = R() * v.s;
      const f = curveFn(v.rows);
      const from = Math.min(top, num('bottom', 1.2));
      // The cylinder, and the bottom spiral (grey).
      cx.fillStyle = 'rgba(127,127,127,0.10)';
      cx.fillRect(v.cx0 - outer, v.Y(top), 2 * outer, v.Y(0) - v.Y(top));
      cx.strokeStyle = css('--text', '#e7eaf0');
      cx.lineWidth = 1.5;
      cx.strokeRect(v.cx0 - outer, v.Y(top), 2 * outer, v.Y(0) - v.Y(top));
      const at = (z) => Math.max(0, f(z / top)) * v.s;
      cx.fillStyle = 'rgba(127,127,127,0.35)';
      cx.fillRect(v.cx0 - at(0), v.Y(from), 2 * at(0), v.Y(0) - v.Y(from));
      // The drink, above the bottom.
      cx.beginPath();
      for (let i = 0; i <= 120; i++) {
        const z = from + ((top - from) * i) / 120;
        i ? cx.lineTo(v.cx0 + at(z), v.Y(z)) : cx.moveTo(v.cx0 + at(z), v.Y(z));
      }
      for (let i = 120; i >= 0; i--) {
        const z = from + ((top - from) * i) / 120;
        cx.lineTo(v.cx0 - at(z), v.Y(z));
      }
      cx.closePath();
      cx.fillStyle = 'rgba(214,166,58,0.35)';
      cx.fill();
      cx.setLineDash([4, 3]);
      cx.strokeStyle = css('--muted', '#9aa3b2');
      cx.lineWidth = 1;
      cx.beginPath();
      cx.moveTo(v.cx0, v.Y(top) - 6);
      cx.lineTo(v.cx0, v.oy + 6);
      cx.stroke();
      cx.setLineDash([]);
      // The inside, both sides, red where it steps more than half a line a layer.
      const most = line() / 2 / Math.max(0.01, num('layer', 0.2));
      const steps = Math.max(40, Math.round(top));
      for (const side of [-1, 1]) {
        for (let i = 0; i < steps; i++) {
          const z0 = (top * i) / steps;
          const z1 = (top * (i + 1)) / steps;
          const a = at(z0) / v.s;
          const b = at(z1) / v.s;
          const steep = Math.abs(b - a) / (z1 - z0) > most;
          cx.strokeStyle = steep ? css('--danger', '#e5484d') : side > 0 ? css('--text', '#e7eaf0') : css('--muted', '#9aa3b2');
          cx.lineWidth = steep ? 2.5 : side > 0 ? 2 : 1.2;
          cx.beginPath();
          cx.moveTo(v.cx0 + side * a * v.s, v.Y(z0));
          cx.lineTo(v.cx0 + side * b * v.s, v.Y(z1));
          cx.stroke();
        }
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
      const n = glassNumbers(v.rows, top, from, num('layer', 0.2));
      cx.fillStyle = css('--muted', '#9aa3b2');
      cx.font = '11px system-ui, sans-serif';
      cx.fillText(`Ø ${Math.round(R() * 2)} · ${Math.round(top)} mm · ${Math.round(n.ml)} ml`, 6, 14);
    },
  });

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
  const corner = () => {
    if (sel < 0 || !rows[sel]) return;
    const next = rows.map((r) => [...r]);
    next[sel] = next[sel][2] ? [next[sel][0], next[sel][1]] : [next[sel][0], next[sel][1], 1];
    setRows(next, 'final');
    ed.draw();
  };
  const presets = el(
    'div',
    { className: 'petal-buttons' },
    Object.keys(GLASSES).map((name) =>
      btn(name, () => {
        sel = -1;
        setRows(/** @type {number[][]} */ (glassRows(name, R() * 2, line())), 'final');
        sync();
        ed.draw();
      }),
    ),
  );
  const hD = numberBox('Handle Ø (inside)', 'mm', () => (rows[sel] ? r6(rows[sel][1] * 2) : ''), (v) => {
    if (!rows[sel]) return;
    const next = rows.map((r) => [...r]);
    next[sel][1] = r6(Math.min(maxInside(R() * 2, line()), Math.max(0, v / 2)));
    setRows(next, 'final');
    ed.draw();
  }, { min: 1, max: 256, step: 0.5 });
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
    el('label', { text: p.label.split(':')[0] || 'Inside' }),
    ed.canvas,
    el('div', { className: 'petal-buttons' }, [btn('+ handle', addHandle), btn('− handle', removeHandle), cornerBtn]),
    presets,
    el('div', { className: 'petal-fields' }, [hD.wrap, hZ.wrap]),
  ]);
}
