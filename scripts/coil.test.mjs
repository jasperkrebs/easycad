// The Coil's physics and its settings (web/js/coil-physics.js, web/js/coil.js): the template's
// settings become the physics' own, and the two lamps settle as the model found in the Coil
// Sketcher (docs/coil.md, "Physics"). The editors themselves are drawn in the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { CoilCore, pushTo } from '../web/js/coil-physics.js';
import { coilSettings, isCoilProject, rowsOf } from '../web/js/coil.js';

const template = readFileSync(new URL('../web/templates/coil.easycad', import.meta.url), 'utf8');

/** The template's own settings, as the app would hold them (lists as rows, % as fractions). */
function defaults() {
  /** @type {Record<string, any>} */
  const v = {};
  for (const line of template.split('\n')) {
    const m = line.match(/^param\s+(\w+)\s*=\s*(\[\[.*?\]\]|"[^"]*"|-?[\d.]+|true|false)\s*(%?)/);
    if (!m) continue;
    const raw = m[2];
    v[m[1]] = raw.startsWith('[') ? JSON.parse(raw) : raw.startsWith('"') ? raw.slice(1, -1) : raw === 'true' ? true : raw === 'false' ? false : Number(raw) * (m[3] ? 0.01 : 1);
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
  assert.equal(S.relFrom, 575);
  assert.equal(S.relTo, 700);
  assert.equal(S.E, 16600);
  assert.equal(S.mount, 'stand');
  assert.equal(S.profile.length, 5);
  assert.deepEqual(S.profile[4], { u: 1, r: 58.5 });
  assert.ok(S.levelEnds);
  // Hanging: the cords, and each end's light.
  const hang = coilSettings((n) => ({ ...v, mount: 'hang', hold: 'rigid fitting', fit_angle: 12 })[n]);
  assert.equal(hang.mount, 'hang');
  assert.equal(hang.holdEnds, 'rigid');
  assert.equal(hang.fitAngle, 12);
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

test('the slender uplight, pushed over, tips its head and still stands', () => {
  const v = defaults();
  const { m, r } = settle(coilSettings((n) => v[n]), 160);
  assert.ok(m.settled, 'settles');
  assert.ok(r.tip > 120 && r.tip < 180, `tips ${r.tip}°`);
  assert.ok(r.stands, 'stands on its ballast');
});

test('stiffer released layers tip less', () => {
  const v = defaults();
  const soft = settle(coilSettings((n) => v[n]), 160).r.tip;
  const stiff = settle(coilSettings((n) => ({ ...v, stiffness: 60000 })[n]), 160).r.tip;
  assert.ok(stiff < soft, `${stiff}° vs ${soft}°`);
});
