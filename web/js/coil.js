// The Coil's own editors in its settings window: the Coil Sketcher's way of drawing the lamp, and
// its physics (docs/coil.md, "Editors"). They edit exactly the template's settings, through the
// same change as every other setting, so the recipe text stays the source of truth:
// - inside / outside: the two sides of the bend, drawn as one silhouette (inside on the right),
//   stretched sideways or true to shape, with zoom (wheel, pinch) and pan; handles (drag, snapped
//   to 0.5 mm, finer zoomed in; double-click to add or remove), each smooth, a corner or with its
//   own tangent arms (table_graph's rows), joined or split; the sides linked or separate, the
//   stem's outside Ø, the selected handle and its tangent in mm and degrees; walls leaning past
//   the limit in red; the released sections drawn over it, each one's edges and the section itself
//   draggable (`released`); the bead coloured by each height's turn time (the lamp releases by
//   time): bonds up to `bond_to` seconds, slips from `slip_from`, unsure between (turnTimes);
// - mount: the usual choice, and under it the coil as it settles once released (standing and
//   tipping, or hanging from its cords, its rigid ends or one cord in the middle), from coil-physics.js, with its readouts; released where
//   the sections are drawn, whether or not the print would slip there.
// The physics only previews: it never changes the G-code. While a handle moves the engine runs at
// preview quality; letting go is one final change.

import { el } from './dom.js';
import { settingRow } from './settings.js';
import { CoilCore, keepPose, pushTo } from './coil-physics.js';
import { button, canvas, css, profileEditor, rowsOf } from './profile-editor.js';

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


export { rowsOf };

/** A list setting's [from, to] rows, each from below to. @param {any} v */
export function sectionsOf(v) {
  const rows = Array.isArray(v) ? v.filter((r) => Array.isArray(r) && r.length >= 2 && Number.isFinite(Number(r[0])) && Number.isFinite(Number(r[1]))) : [];
  return rows.map((r) => [Math.min(Number(r[0]), Number(r[1])), Math.max(Number(r[0]), Number(r[1]))]);
}

/**
 * Each height's turn time on the lamp, as the template prints it (web/templates/coil.easycad):
 * the bonded or the released seconds per turn, blended over a layer where a section starts and
 * ends, never quicker than the turn takes at the flow setting (2π r of the bead's cross-section,
 * the engine's w·h less the rounded sides). `at(z)` gives the seconds and what they predict.
 * @param {(name: string) => any} val a setting's current value
 */
export function turnTimes(val) {
  const names = ['height', 'layer', 'line', 'flow', 'turn_bonded', 'turn_released', 'bond_to', 'slip_from', 'inside', 'outside', 'released', 'bumps', 'bump_depth', 'bump_above', 'first_h', 'bottom', 'start'];
  const key = JSON.stringify(names.map((n) => val(n)));
  if (timesCache && timesCache.key === key) return timesCache.times;
  const times = makeTimes(val);
  timesCache = { key, times };
  return times;
}
/** The last turnTimes, by its settings: the editor asks for every bit of the bead it draws. */
let timesCache = null;
/** @param {(name: string) => any} val */
function makeTimes(val) {
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  const H = num('height', 700);
  const layer = Math.max(0.01, num('layer', 2.5));
  const line = num('line', 5.5);
  const flow = Math.max(1e-6, num('flow', 200));
  const bonded = num('turn_bonded', 60);
  const released = num('turn_released', 140);
  const bondTo = num('bond_to', 80);
  const slipFrom = num('slip_from', 130);
  const inside = CoreGraph(rowsOf(val('inside')));
  const outside = CoreGraph(rowsOf(val('outside')));
  const secs = sectionsOf(val('released'));
  const area = line * layer - (1 - Math.PI / 4) * layer * layer;
  // 0 outside every section, 1 inside, rising over a layer from each section's bottom and
  // falling over a layer from its top (the template's straight graph).
  const rel = (z) => {
    let best = 0;
    for (const [a, b] of secs) best = Math.max(best, Math.min(Math.max((z - a) / layer, 0), 1) * Math.min(Math.max((b + layer - z) / layer, 0), 1));
    return Math.min(1, best);
  };
  // The turn with the bumps (the template's): the last one ending at or below the lowest section,
  // `bump_above` lower. Its line is wider by half the bumps' depth on average, and slower by as much.
  const bottom = num('bottom', 0);
  const firstH = num('first_h', layer);
  const z0 = bottom > 0.5 ? firstH + (bottom - 1) * layer : String(val('start')) === 'ramp' ? 0 : firstH;
  const bumpTurn = Math.floor((Math.min(...secs.map((s) => s[0])) - z0) / layer + 0.001) - 1 - num('bump_above', 0);
  const bumped = num('bumps', 0) > 0.5 && secs.length > 0 && bumpTurn > 0.5;
  const bumpZ = z0 + layer * bumpTurn;
  const fatter = 1 + (num('bump_depth', 0) * layer) / area / 2;
  const at = (z) => {
    const fat = bumped && z > bumpZ && z < bumpZ + layer ? fatter : 1;
    const u = Math.min(1, Math.max(0, z / H));
    const r = Math.max(2, (inside(u) + outside(u)) / 2);
    const atFlow = (2 * Math.PI * r * area) / flow;
    const part = rel(z);
    const t = Math.max(bonded + part * (released - bonded), atFlow) * fat;
    const state = t >= slipFrom ? 'slip' : t <= bondTo ? 'bond' : 'unsure';
    return { t, state, flow: (2 * Math.PI * r * area * fat) / t, r, part, drawn: part > 0.5 };
  };
  return { at, H, bondTo, slipFrom };
}
const CoreGraph = (rows) => CoilCore.tableGraph(rows);

/**
 * The physics' settings (coil-physics.js) from the Coil project's settings: the same shape the
 * engine prints (its smooth curve, level at both ends) and the same band.
 * @param {(name: string) => any} val a setting's current value
 */
export function coilSettings(val) {
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  const prof = (name) => rowsOf(val(name)).map((row) => ({ u: row[0], r: row[1], row }));
  // "hang rigid": both ends held where they are, at one angle. Projects from before 26 Dec 2026
  // say it with a setting of its own (`hold`).
  const mount = String(val('mount'));
  const hang = mount === 'hang' || mount === 'hang rigid';
  // One cord in the middle, both ends free and drooping.
  const middle = mount === 'hang middle';
  const rigid = mount === 'hang rigid' || String(val('hold')) === 'rigid fitting';
  const lightG = num('light_weight', 0);
  return {
    H: num('height', 700),
    scale: 1,
    profile: prof('inside'),
    profile2: prof('outside'),
    levelEnds: true,
    tipDir: num('bend_dir', 0),
    // Released in the sections as drawn, whatever the print would do: the editor's colours say that.
    relFrom: 0,
    relTo: 0,
    relAt: ((times) => (z) => times.at(z).drawn)(turnTimes(val)),
    hinge: false,
    hingeW: 40,
    maxOver: 55,
    bead: num('line', 5),
    lh: num('layer', 2.5),
    density: num('density', 1.25),
    E: Math.max(1, num('stiffness', 2500)),
    mount: middle ? 'middle' : hang ? 'hang' : 'stand',
    // A percentage is held as it's shown: 50 is the middle.
    cordAt: num('cord_at', 50) / 100,
    innerCord: val('inner_cord') !== false,
    push: num('push', 160),
    ballast: hang || middle ? 0 : num('ballast', 0),
    span: mount === 'hang rigid' ? num('end_distance', 260) : num('cord_spacing', 260),
    hangZ: num('hang_height', 1700),
    cordLen: num('cord_length', 600),
    holdEnds: rigid ? 'rigid' : 'cord',
    fitAngle: num('fit_angle', 0),
    lightMode: (hang || middle) && lightG > 0 ? 'ends' : 'none',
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
    inside: (p, value, change) =>
      profileEditor(p, change, {
        val,
        num,
        redraws,
        names: { inside: 'inside', outside: 'outside' },
        maxLean: () => MAX_LEAN,
        sections: { list: 'released', shown: isLamp },
        tint: (z) => (isLamp() ? colours()[turnTimes(val).at(z).state] : null),
        legend: () => (isLamp() ? [['bonds', colours().bond], ['unsure', colours().unsure], ['slips', colours().slip]] : []),
        info: () => (isLamp() ? timesInfo(turnTimes(val)) : ''),
      }),
    // Drawn together with the inside, in one editor.
    outside: () => el('div', { style: 'display:none' }),
    released: (p, value, change) => rebuiltRow(p, value, change, val),
    mount: (p, value, change) => physicsView(p, value, change, { val, isLamp }),
  };
}

/** A list setting's usual table, made again when an editor changes it (the sections' edges). */
function rebuiltRow(p, value, change, val) {
  const host = el('div');
  let shown = JSON.stringify(value);
  host.append(settingRow(p, value, change));
  redraws.add(() => {
    const v = val(p.name);
    const now = JSON.stringify(v);
    if (now === shown || host.contains(document.activeElement)) return;
    shown = now;
    host.replaceChildren(settingRow(p, v, change));
  });
  return host;
}

/** The bead's colours for each prediction (the app's own: text, warning, accent). */
const colours = () => ({ bond: css('--text', '#e7eaf0'), unsure: css('--warn', '#ffb454'), slip: css('--accent', '#4f9dff') });

/**
 * The editor's bottom line: the turn times and the flows they take, bonded and released, by the
 * sections as drawn. Where turns meant to bond are too wide to print in time, what it takes instead.
 */
export function timesInfo(times) {
  const all = [];
  for (let k = 0; k <= 400; k++) all.push(times.at((k / 400) * times.H));
  const span = (xs) => {
    if (!xs.length) return '–';
    const [a, b] = [Math.round(Math.min(...xs)), Math.round(Math.max(...xs))];
    return a === b ? `${a}` : `${a}–${b}`;
  };
  // Not the layer where a section eases in or out: that one is meant to be between.
  const bond = all.filter((a) => a.part === 0);
  const rel = all.filter((a) => a.part === 1);
  const slow = bond.filter((a) => a.state !== 'bond');
  if (slow.length) {
    const need = Math.ceil(Math.max(...slow.map((a) => (a.t * a.flow) / times.bondTo)));
    return `bonded turns take ${span(slow.map((a) => a.t))} s: needs flow ${need}, or a smaller bead`;
  }
  return `bonded ${span(bond.map((a) => a.t))} s, ${span(bond.map((a) => a.flow))} mm³/s · released ${span(rel.map((a) => a.t))} s, ${span(rel.map((a) => a.flow))} mm³/s`;
}


/** The steepest a wall may lean (from upright, either way) before the editor marks it red. */
const MAX_LEAN = 55;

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
    const middle = model.middle;
    const C = CoilCore.coil(model, 24, false);
    const phi = model.phi;
    // A side view across the bend (the cords' plane when hanging).
    const hx = (i) => (hang || middle ? C.pts[i * 3] : C.pts[i * 3] * Math.cos(phi) + C.pts[i * 3 + 1] * Math.sin(phi));
    const stub = Math.max(40, model.lay[0].r);
    const stubs = hang && model.rigid ? [-1, 1].map((side) => [(side * S.span) / 2 + side * stub * Math.sin(model.betaB), S.hangZ + stub * Math.cos(model.betaB)]) : null;
    const cords = () => [
      [model.TA[0], model.TA[2]],
      [model.TB[0], model.TB[2]],
    ];
    const floor = () => [
      [0, 0],
      [0, S.H * 0.2],
    ];
    // One cord: as much of it as the coil is wide in the middle, not all the way to the ceiling.
    const cord = middle ? [[model.P[0], model.P[2]], [model.P[0], model.P[2] + Math.min(S.cordLen, 2 * model.lay[model.cut].r)]] : null;
    const extra = stubs ?? cord ?? (hang ? cords() : floor());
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
    if (!hang && !middle) z0 = Math.min(z0, 0);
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
    if (cord) {
      cx.moveTo(X(cord[0][0]), Y(cord[0][1]));
      cx.lineTo(X(cord[1][0]), Y(cord[1][1]));
    } else if (hang) {
      // The cords (or rigid fittings) from the ceiling to each end.
      const e = (model.Ns - 1) * 3;
      const endB = model.Ns ? [model.C[e], model.C[e + 2]] : [model.B[0], model.B[2]];
      if (model.rigid) {
        // Rigid: a stub out of each end along its own axis.
        [model.A, model.B].forEach((end, i) => {
          cx.moveTo(X(end[0]), Y(end[2]));
          cx.lineTo(X(stubs[i][0]), Y(stubs[i][1]));
        });
      } else {
        cx.moveTo(X(model.TA[0]), Y(model.TA[2]));
        cx.lineTo(X(model.A[0]), Y(model.A[2]));
        cx.moveTo(X(model.TB[0]), Y(model.TB[2]));
        cx.lineTo(X(endB[0]), Y(endB[1]));
        cx.moveTo(X(model.TA[0]) - 20, Y(model.TA[2]));
        cx.lineTo(X(model.TB[0]) + 20, Y(model.TB[2]));
      }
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
    if (model.middle) {
      const [a, b] = r.ends.map((q) => q.toFixed(0));
      const level = Math.abs(r.tilt) < 0.5 ? 'hangs level' : `tilts ${Math.abs(r.tilt).toFixed(0)}°`;
      return `Ends turn down ${a === b ? `${a}°` : `${b}° / ${a}°`} · ${level} · ${r.width.toFixed(0)} mm wide, ${r.sag.toFixed(0)} mm tall · widest gap ${r.gap.toFixed(0)} mm · ${kg}${state}`;
    }
    if (!model.hang) {
      return `Tips ${r.tip.toFixed(0)}° · ${!r.stands ? 'falls over' : r.feet > 1 ? 'stands on both ends' : 'stands'} · widest gap ${r.gap.toFixed(0)} mm · ${kg}${state}`;
    }
    const ends = `ends tilt ${r.tiltA.toFixed(0)}° / ${r.tiltB.toFixed(0)}°`;
    const held = model.rigid
      ? `fittings take ${r.holdA.toFixed(1)} / ${r.holdB.toFixed(1)} N·m, ${r.forceA.toFixed(1)} / ${r.forceB.toFixed(1)} N`
      : `cords ${r.tA.toFixed(1)} / ${r.tB.toFixed(1)} N${r.slack ? ' (B slack)' : ''}`;
    return `Hangs ${r.sag.toFixed(0)} mm below ${model.rigid ? 'its ends' : 'the cords'} · ${ends} · ${held} · ${kg}${state}`;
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
    const push = S.mount !== 'stand' ? 180 : S.push;
    if (key === shapeKey && push === pushed && !again) return;
    const old = model;
    if (key !== shapeKey || !old) {
      model = CoilCore.makeModel(S, CoilCore.layers(S));
      if (!old || again || push !== pushed || !keepPose(model, old)) pushTo(model, push);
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
