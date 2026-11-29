// The Petal's editors' geometry (web/js/petal.js): the curve as the engine reads it, the globe and
// the presets. The editors themselves are drawn in the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { curveFn, globe, maxRadius, presetRows, isPetalProject } from '../web/js/petal.js';

test('a curve passes through its points and never overshoots them', () => {
  const f = curveFn([[0, 50], [0.5, 80], [1, 50]]);
  assert.equal(f(0), 50);
  assert.equal(f(0.5), 80);
  for (let i = 0; i <= 100; i++) assert.ok(f(i / 100) <= 80 + 1e-9);
});

test('a corner splits the curve: straight lines on either side of it', () => {
  const f = curveFn([[0, 100], [0.5, 50, 1], [1, 50]]);
  assert.ok(Math.abs(f(0.25) - 75) < 1e-9);
  assert.ok(Math.abs(f(0.75) - 50) < 1e-9);
});

test('the globe is a sphere through the widest radius, cut at its openings', () => {
  const R = 100;
  const g = globe(R, 0.45, 0.45);
  const expected = 2 * Math.sqrt(R * R - (0.45 * R) ** 2);
  assert.ok(Math.abs(g.height - expected) <= 1.25, `${g.height} vs ${expected}`);
  assert.ok(Math.abs(g.rows[0][1] - 45) < 1e-6);
  assert.ok(Math.abs(g.rows[g.rows.length - 1][1] - 45) < 1e-6);
  assert.ok(Math.abs(maxRadius(g.rows) - R) < 0.5);
  // A bottom opening of 100 %: the upper half, open at its widest.
  const dome = globe(R, 0.45, 1);
  assert.ok(Math.abs(dome.rows[0][1] - R) < 1e-6);
});

test('a preset keeps the shade’s widest radius', () => {
  for (const name of ['Cylinder', 'Bell', 'Flare', 'Cone']) {
    const rows = presetRows(name, 70, 6);
    assert.ok(Math.abs(maxRadius(rows) - 70) < 0.5, name);
  }
});

test('old Thread pendant project files are Petals too', () => {
  assert.ok(isPetalProject({ project: 'Petal' }));
  assert.ok(isPetalProject({ project: 'Thread pendant' }));
  assert.ok(!isPetalProject({ project: 'Lamp' }));
});
