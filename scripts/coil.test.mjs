// The Coil's physics and its settings (web/js/coil-physics.js, web/js/coil.js): the template's
// settings become the physics' own, and the two lamps settle as the model found in the Coil
// Sketcher (docs/coil.md, "Physics"). The editors themselves are drawn in the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { CoilCore, keepPose, pushTo } from '../web/js/coil-physics.js';
import { coilSettings, isCoilProject, rowsOf, sectionsOf, timesInfo, turnTimes } from '../web/js/coil.js';

const template = readFileSync(new URL('../fixtures/templates/coil.easycad', import.meta.url), 'utf8');

/** The template's own settings, as the app would hold them (lists as rows, 50 % as 50). */
function defaults() {
  /** @type {Record<string, any>} */
  const v = {};
  for (const line of template.split('\n')) {
    const m = line.match(/^param\s+(\w+)\s*=\s*(\[\[.*?\]\]|"[^"]*"|-?[\d.]+|true|false)/);
    if (!m) continue;
    const raw = m[2];
    v[m[1]] = raw.startsWith('[') ? JSON.parse(raw) : raw.startsWith('"') ? raw.slice(1, -1) : raw === 'true' ? true : raw === 'false' ? false : Number(raw);
  }
  return v;
}

const settle = (S, push, steps = 4000) => {
  const m = CoilCore.makeModel(S, CoilCore.layers(S));
  pushTo(m, push);
  CoilCore.settle(m, steps);
  return { m, r: CoilCore.results(m) };
};

test('the Coil is recognised by its project name', () => {
  assert.ok(isCoilProject({ project: 'Coil' }));
  assert.ok(!isCoilProject({ project: 'Petal' }));
});

test('rows are sorted, finite, and never empty', () => {
  assert.deepEqual(rowsOf([[1, 40], [0, 30], [0.5, NaN]]), [[0, 30], [1, 40]]);
  assert.deepEqual(rowsOf([]), [[0, 30]]);
  assert.deepEqual(rowsOf(undefined), [[0, 30]]);
});

test("the template's settings become the physics' own", () => {
  const v = defaults();
  const S = coilSettings((n) => v[n]);
  assert.equal(S.H, 700);
  assert.equal(S.lh, 2.5);
  assert.equal(S.bead, 5.5);
  // Released in the section as drawn: the default, 575..700 mm.
  assert.equal(S.relAt(300), false);
  assert.equal(S.relAt(600), true);
  assert.equal(S.relAt(690), true);
  assert.equal(S.E, 2500);
  assert.equal(S.mount, 'stand');
  assert.equal(S.profile.length, 5);
  assert.deepEqual(S.profile[4], { u: 1, r: 58.5, row: [1, 58.5] });
  assert.ok(S.levelEnds);
  // Hanging: the cords, and each end's light.
  const hang = coilSettings((n) => ({ ...v, mount: 'hang rigid', end_distance: 340, fit_angle: 12 })[n]);
  assert.equal(hang.mount, 'hang');
  assert.equal(hang.holdEnds, 'rigid');
  assert.equal(hang.fitAngle, 12);
  assert.equal(hang.span, 340);
  // A project from before "hang rigid" says it with `hold`.
  assert.equal(coilSettings((n) => ({ ...v, mount: 'hang', hold: 'rigid fitting' })[n]).holdEnds, 'rigid');
  assert.equal(coilSettings((n) => ({ ...v, mount: 'hang' })[n]).holdEnds, 'cord');
  assert.equal(hang.lightMode, 'ends');
  assert.equal(hang.endG, 150);
  assert.equal(hang.ballast, 0);
});

test('the physics follows the shape the engine prints (its smooth curve, level at both ends)', () => {
  const f = CoilCore.levelSpline([0, 0.5, 1], [10, 20, 10]);
  assert.equal(f(0), 10);
  assert.equal(f(0.5), 20);
  assert.equal(f(0.25), 15);
  // Level at the ends: barely moving just inside them.
  assert.ok(Math.abs(f(0.001) - 10) < 1e-3);
});

test("rows keep their handles, and the physics reads them as the engine's table_graph does", () => {
  assert.deepEqual(rowsOf([[1, 40, 1], [0, 30, 2, 0, 0, 0.5, 0.5]]), [[0, 30, 2, 0, 0, 0.5, 0.5], [1, 40, 1]]);
  // The closed forms the engine's own test pins (blocks_tests.rs, table_graph).
  const corner = CoilCore.tableGraph([[0, 0], [1, 10, 1], [3, 0]]);
  assert.equal(corner(1), 10);
  assert.ok(Math.abs((10 - corner(0.999)) / 0.001 - 10) < 0.05);
  assert.ok(Math.abs((10 - corner(1.001)) / 0.001 - 5) < 0.05);
  const long = CoilCore.tableGraph([[0, 0, 2, 4, 4, 0.5, 0.5], [1, 0, 2, -4, -4, 0.5, 0.5]]);
  const short = CoilCore.tableGraph([[0, 0, 2, 4, 4, 0.1, 0.1], [1, 0, 2, -4, -4, 0.1, 0.1]]);
  assert.ok(Math.abs(long(0.5) - 1.5) < 1e-12 && Math.abs(short(0.5) - 0.3) < 1e-12);
  // Plain rows: exactly the smooth curve.
  const plain = CoilCore.tableGraph([[0, 30], [1, 40], [2, 40], [3, 28]]);
  const smooth = CoilCore.levelSpline([0, 1, 2, 3], [30, 40, 40, 28]);
  for (let x = 0; x <= 3; x += 0.05) assert.equal(plain(x), smooth(x));
  // The physics' layers follow a corner in the profile.
  const v = defaults();
  const S = coilSettings((n) => ({ ...v, inside: [[0, 30], [0.5, 50, 1], [1, 30]], outside: [[0, 30], [0.5, 50, 1], [1, 30]] })[n]);
  const r = CoilCore.radiusFn(S.profile, S.H, 1, true);
  assert.ok(Math.abs(r(S.H / 2) - 50) < 1e-9);
  assert.ok(r(S.H * 0.45) < CoilCore.radiusFn(S.profile.map(({ u, r }) => ({ u, r })), S.H, 1, true)(S.H * 0.45));
});

test('the slender uplight, pushed over, tips its head and still stands', () => {
  const v = defaults();
  const { m, r } = settle(coilSettings((n) => v[n]), 160);
  assert.ok(m.settled, 'settles');
  assert.ok(r.tip > 120 && r.tip < 180, `tips ${r.tip}°`);
  assert.ok(r.stands, 'stands on its ballast');
});

test("the owner's print 36, its head hanging free past a table's edge, rests at the angle it was measured at", () => {
  // Ø80 straight, 200 mm, the neck released 60..124 mm, its beads measured 7 × 4 mm. About 139° in
  // the owner's photo, and it comes back there pushed further or lifted (26 Dec 2026).
  const straight = [[0, 37], [1, 37]];
  const v = { ...defaults(), height: 204, inside: straight, outside: straight, released: [[60, 122]], layer: 4, line: 7, flow: 80, turn_released: 150 };
  for (const push of [90, 120, 160, 180]) {
    // Lifted: the floor far below.
    const { m, r } = settle({ ...coilSettings((n) => v[n]), lift: 300 }, push);
    assert.ok(m.settled, `settles from ${push}°`);
    assert.ok(r.tip > 134 && r.tip < 145, `from ${push}° rests at ${r.tip}°`);
  }
});

test('stiffer released layers tip less', () => {
  const v = defaults();
  const soft = settle(coilSettings((n) => v[n]), 160).r.tip;
  const stiff = settle(coilSettings((n) => ({ ...v, stiffness: 60000 })[n]), 160).r.tip;
  assert.ok(stiff < soft, `${stiff}° vs ${soft}°`);
});

test('each height has the turn time the template prints, and what it predicts', () => {
  const v = defaults();
  const times = turnTimes((n) => v[n]);
  // 60 s a bonded turn, 140 s a released one (575..700 mm), at any width: the flow (200 mm³/s)
  // is fast enough everywhere.
  assert.equal(times.at(300).t, 60);
  assert.equal(times.at(300).state, 'bond');
  assert.equal(times.at(650).t, 140);
  assert.equal(times.at(650).state, 'slip');
  // Easing in over a layer (2.5 mm) from the section's bottom: half way, half way between.
  assert.ok(Math.abs(times.at(576.25).t - 100) < 1e-9);
  assert.equal(times.at(576.25).state, 'unsure');
  // At 20 mm³/s a turn about 27 mm out takes longer than asked: 2π r · 12.41 mm² / 20 ≈ 105 s,
  // past bonds-up-to (80 s), so unsure.
  const slow = turnTimes((n) => ({ ...v, flow: 20 })[n]);
  const t = slow.at(300);
  assert.ok(t.t > 100 && t.t < 110, `${t.t}`);
  assert.equal(t.state, 'unsure');
  // The flow each turn takes: its volume over its time.
  assert.ok(Math.abs(times.at(300).flow - (2 * Math.PI * times.at(300).r * 12.4087) / 60) < 0.01);
});

test('the turn with the bumps takes longer at the same flow', () => {
  // Ø78, a 5 × 9 line, released from 110 mm: 12 bumps 3 mm deep on the turn from 105 to 110 mm
  // (the template's own test, coil_tests.rs), the line on average 1.5 mm wider there.
  const v = { ...defaults(), height: 300, inside: [[0, 34.5]], outside: [[0, 34.5]], released: [[110, 200]], layer: 5, first_h: 5, line: 9, flow: 150, bumps: 12, bump_depth: 3, bump_above: 0 };
  const times = turnTimes((n) => v[n]);
  const [plain, bumped] = [times.at(102), times.at(107)];
  assert.ok(Math.abs(bumped.t / plain.t - (1 + 7.5 / 39.635)) < 1e-3, `${bumped.t} s`);
  assert.ok(Math.abs(bumped.flow - plain.flow) < 1e-9);
  assert.equal(turnTimes((n) => ({ ...v, bump_above: 1 })[n]).at(107).t, plain.t);
  assert.equal(turnTimes((n) => ({ ...v, bumps: 0 })[n]).at(107).t, plain.t);
});

test('the lamp can release several sections', () => {
  const v = { ...defaults(), released: [[250, 200], [400, 450]] };
  assert.deepEqual(sectionsOf(v.released), [[200, 250], [400, 450]]);
  const times = turnTimes((n) => v[n]);
  const states = [150, 220, 320, 420, 550].map((z) => times.at(z).state);
  assert.deepEqual(states, ['bond', 'slip', 'bond', 'slip', 'bond']);
  // The physics releases the same layers.
  const S = coilSettings((n) => v[n]);
  const lay = CoilCore.layers(S);
  const rel = (z) => lay.find((l) => l.z > z).rel;
  assert.deepEqual([150, 220, 320, 420, 550].map(rel), [false, true, false, true, false]);
});

test('held rigid, a new angle turns both ends, and they stay the set distance apart', () => {
  // The owner's Ø140 coil: 350 mm, released in the middle.
  const side = [[0, 65.5], [1, 65.5]];
  const v = { ...defaults(), height: 350, inside: side, outside: side, released: [[100, 250]], layer: 6, line: 9, flow: 240, turn_bonded: 80, mount: 'hang rigid', end_distance: 400 };
  const model = (over) => {
    const S = coilSettings((n) => ({ ...v, ...over })[n]);
    return CoilCore.makeModel(S, CoilCore.layers(S));
  };
  const first = model({ fit_angle: 0 });
  pushTo(first, 180);
  CoilCore.settle(first, 1500);
  // The slider moved: the preview goes on from the pose it had.
  const next = model({ fit_angle: 60 });
  assert.ok(keepPose(next, first));
  CoilCore.settle(next, 1500);
  const r = CoilCore.results(next);
  assert.ok(Math.abs(r.tiltA - 60) < 2 && Math.abs(r.tiltB - 60) < 2, `${r.tiltA}° and ${r.tiltB}°`);
  const e = (next.Ns - 1) * 3;
  assert.ok(Math.abs(next.C[e] - next.A[0] - 400) < 3, `${next.C[e] - next.A[0]} mm apart`);
  // The same both sides: each end carries half the weight (and pulls or pushes sideways as much), the lowest turn in the middle, also held
  // close together and at a steep angle, where it can rest two ways.
  for (const over of [{ fit_angle: 0 }, { fit_angle: 60 }, { fit_angle: 60, end_distance: 200 }, { fit_angle: 90, end_distance: 600 }]) {
    const m = model(over);
    CoilCore.settle(m, 1000);
    const q = CoilCore.results(m);
    const at = JSON.stringify(over);
    assert.ok(m.settled && q.missB < 0.5, `${at}: settles at its end (${q.missB} mm off)`);
    assert.ok(Math.abs(q.forceA - q.forceB) < 0.5 && q.forceA > (q.mass * 9.81) / 2 - 0.5, `${at}: ${q.forceA} and ${q.forceB} N`);
    let low = 0;
    for (let j = 0; j < m.Ns; j++) if (m.C[j * 3 + 2] < m.C[low * 3 + 2]) low = j;
    assert.ok(Math.abs(m.C[low * 3]) < 15, `${at}: lowest ${m.C[low * 3]} mm off the middle`);
  }
  // From cords to rigid ends nothing is kept.
  assert.ok(!keepPose(model({ fit_angle: 0 }), model({ mount: 'hang' })));
});

test('the preview opens the sections as drawn, also where the bead is too much to bond in time', () => {
  // The owner's arch: Ø140, a 6 × 9 bead at a flow of 80, so every turn takes about 238 s and is
  // predicted to slip. The shape still opens only where it's drawn; the editor says what it takes.
  const side = [[0, 65.5], [1, 65.5]];
  const v = { ...defaults(), height: 350, inside: side, outside: side, released: [[100, 250]], layer: 6, line: 9, flow: 80, turn_bonded: 80, turn_released: 150, ballast: 0 };
  const val = (n) => v[n];
  const times = turnTimes(val);
  assert.equal(times.at(50).state, 'slip');
  assert.deepEqual([50, 175, 300].map((z) => times.at(z).drawn), [false, true, false]);
  assert.match(timesInfo(times), /^bonded turns take 238 s: needs flow 239, or a smaller bead$/);
  const S = coilSettings(val);
  assert.deepEqual([50, 175, 300].map((z) => S.relAt(z)), [false, true, false]);
  // Pushed right over, it stands as an arch on both ends; pushed a little, it springs back up.
  const { m, r } = settle(S, 180);
  assert.ok(m.settled && r.tip > 175, `${r.tip}°`);
  assert.equal(r.feet, 2);
  assert.ok(r.stands, 'stands on both ends');
  assert.equal(settle(S, 5).r.feet, 1);
  // Enough flow: the times again.
  assert.match(timesInfo(turnTimes((n) => ({ ...v, flow: 240 })[n])), /^bonded 80 s/);
});

test('hung from one cord in the middle, both halves fan down the same, level under the cord', () => {
  // The owner's sketch (26 Dec 2026): a bonded middle lying on its side, a fan at each end.
  const side = [[0, 66.5], [1, 66.5]];
  const v = { ...defaults(), height: 320, inside: side, outside: side, released: [[8, 40], [280, 312]], layer: 4, line: 7, flow: 150, turn_bonded: 68, turn_released: 150, mount: 'hang middle', light_weight: 60, light_depth: 5 };
  const model = (over = {}) => {
    const S = coilSettings((n) => ({ ...v, ...over })[n]);
    const m = CoilCore.makeModel(S, CoilCore.layers(S));
    pushTo(m, 180);
    CoilCore.settle(m, 3000);
    return { m, r: CoilCore.results(m) };
  };
  const { m, r } = model();
  assert.ok(m.settled, 'settles');
  assert.ok(Math.abs(r.ends[0] - r.ends[1]) < 0.5 && r.ends[0] > 75 && r.ends[0] < 105, `ends ${r.ends}°`);
  assert.ok(Math.abs(r.tilt) < 0.2, `tilts ${r.tilt}°`);
  // Under the cord: the middle of the printed height, as the setting's 50 % says.
  assert.equal(v.cord_at, 50);
  assert.ok(Math.abs(m.cut - m.lay.length / 2) <= 1, `held at turn ${m.cut} of ${m.lay.length}`);
  // Its weight: every turn once, and a light in each end.
  const mass = CoilCore.layers(m.S).reduce((sum, q) => sum + q.mass, 0) + 0.12;
  assert.ok(Math.abs(r.mass - mass) < 1e-9, `${r.mass} kg`);
  // The spiral stays one unbroken curve: no step longer than a turn's own and the widest gap's.
  const C = CoilCore.coil(m, 24, false);
  for (let i = 1; i < C.n; i++) {
    const d = Math.hypot(...[0, 1, 2].map((w) => C.pts[i * 3 + w] - C.pts[(i - 1) * 3 + w]));
    assert.ok(d < 25, `a jump of ${d} mm at ${i}`);
  }
  // The outside of the bend is up, under the cord: the bead's edge touches it.
  const mid = CoilCore.coil(m, 24, false).pts;
  let top = -Infinity;
  for (let i = Math.round(m.cut) * 24; i < (m.cut + 1) * 24; i++) top = Math.max(top, mid[i * 3 + 2]);
  assert.ok(Math.abs(top + 3.5 - m.S.hangZ) < 0.5, `${top}`);
  // Without the cord along the inside the turns come apart as they hang: a longer lamp.
  const loose = model({ inner_cord: false }).r;
  assert.ok(loose.sag > r.sag + 20, `${loose.sag} and ${r.sag} mm`);
  // Held off its middle the heavy side goes down (the printed top's, held nearer the bed).
  const off = model({ cord_at: 45 });
  assert.ok(off.m.settled && off.r.tilt > 3, `tilts ${off.r.tilt}°`);
  assert.ok(Math.abs(model({ cord_at: 55 }).r.tilt + off.r.tilt) < 0.5, 'the same the other way');
  // Nothing released, or only one end: still an answer.
  assert.ok(model({ released: [] }).m.settled);
  const one = model({ released: [[280, 312]] }).r;
  assert.ok(one.ends[0] > 60 && one.ends[1] < 30, `ends ${one.ends}°`);
  // The bend's direction on the bed changes nothing in how it hangs.
  assert.ok(Math.abs(model({ bend_dir: 90 }).r.width - r.width) < 2);
});

test('hung from the middle, the slopes the solver uses are the energy\'s own', () => {
  // One half's energy falls at every step until it rests, with a wide outside and a light in the end.
  const v = { ...defaults(), height: 300, inside: [[0, 50], [1, 60]], outside: [[0, 70], [1, 80]], released: [[10, 60], [240, 290]], layer: 4, line: 7, mount: 'hang middle' };
  const S = coilSettings((n) => v[n]);
  const m = CoilCore.makeModel(S, CoilCore.layers(S));
  CoilCore.settle(m, 3000);
  assert.ok(m.settled);
  const E0 = CoilCore.fkAll(m);
  for (const h of m.halves) {
    for (let i = 0; i < h.pl.x.length; i++) {
      for (const d of [1e-3, -1e-3]) {
        const step = i % 2 ? d * 10 : d;
        h.pl.x[i] += step;
        assert.ok(CoilCore.fkAll(m) > E0 - 1e-6, `lower with unknown ${i} moved ${step}`);
        h.pl.x[i] -= step;
      }
    }
  }
});
