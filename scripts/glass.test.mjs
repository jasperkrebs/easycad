// The Champagne glass's editor (web/js/glass.js): its presets and the numbers it shows, against
// the template. The editor itself is drawn in the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { GLASSES, glassNumbers, glassRows, isGlassProject, maxInside } from '../web/js/glass.js';

const template = readFileSync(new URL('../fixtures/templates/champagne-glass.easycad', import.meta.url), 'utf8');

test('the template opens with the Flute, and is the glass', () => {
  assert.ok(isGlassProject({ project: template.match(/^project "(.+)"/m)?.[1] }));
  assert.ok(!isGlassProject({ project: 'Petal' }));
  const rows = JSON.parse(template.match(/^param profile\s*=\s*(\[\[.+?\]\])/m)?.[1] ?? 'null');
  assert.deepEqual(rows, glassRows('Flute', 70, 0.45));
});

test('presets scale with the cylinder and stay inside the wings and the wall', () => {
  for (const name of Object.keys(GLASSES)) {
    for (const d of [40, 70, 120]) {
      const rows = glassRows(name, d, 0.45);
      assert.ok(rows.every((r) => r[1] >= 0 && r[1] <= maxInside(d, 0.45) + 1e-9), `${name} at ${d}`);
      assert.equal(rows[0][0], 0);
      assert.equal(rows[rows.length - 1][0], 1);
    }
  }
  assert.equal(glassRows('nothing', 70, 0.45), null);
  // The engine's limit: the outer wall's middle less two and a half lines.
  assert.equal(maxInside(70, 0.45), 35 - 0.225 - 2.5 * 0.45);
});

test('the volume and the most the inside moves in a layer, as the engine counts them', () => {
  // A straight 20 mm radius from 100 mm to 200 mm: π r² h.
  const n = glassNumbers([[0, 20], [1, 20]], 200, 100);
  assert.ok(Math.abs(n.ml - (Math.PI * 400 * 100) / 1000) < 0.01, `${n.ml}`);
  assert.ok(n.step < 1e-9);
  // A cone widening 1 mm a mm: 0.2 mm a 0.2 mm layer.
  const c = glassNumbers([[0, 1], [1, 101]], 100, 0, 0.2);
  assert.ok(Math.abs(c.step - 0.2) < 0.01, `${c.step}`);
  // The Flute above its 1.2 mm bottom, as the engine reports it.
  const f = glassNumbers(glassRows('Flute', 70, 0.45), 220, 1.2);
  assert.ok(f.ml > 250 && f.ml < 350, `${f.ml}`);
});
