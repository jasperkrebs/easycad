// The Champagne glass's editor (web/js/glass.js): its presets and the numbers it shows, against
// the template. The editor itself is drawn in the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { GLASSES, glassNumbers, glassRows, isGlassProject } from '../web/js/glass.js';

const template = readFileSync(new URL('../web/templates/champagne-glass.easycad', import.meta.url), 'utf8');
const param = (name) => template.match(new RegExp(`^param ${name}\\s*=\\s*(.+?)\\s{2,}`, 'm'))?.[1];

test('the template opens with the Flute, and is the glass', () => {
  assert.ok(isGlassProject({ project: template.match(/^project "(.+)"/m)?.[1] }));
  assert.ok(!isGlassProject({ project: 'Petal' }));
  const rows = JSON.parse(template.match(/^param profile\s*=\s*(\[\[.+?\]\])/m)?.[1] ?? 'null');
  assert.deepEqual(rows, glassRows('Flute', 70, 0.45));
  assert.equal(Number.parseFloat(param('bowl')), Math.round(GLASSES.Flute.bowl * 220 * 2) / 2);
});

test('presets scale with the cylinder and stay inside it', () => {
  for (const name of Object.keys(GLASSES)) {
    for (const d of [40, 70, 120]) {
      const rows = glassRows(name, d, 0.45);
      assert.ok(rows.every((r) => r[1] >= 0.45 && r[1] <= d / 2 - 4 * 0.45 + 1e-9), `${name} at ${d}`);
      assert.equal(rows[0][0], 0);
      assert.equal(rows[rows.length - 1][0], 1);
    }
  }
  assert.equal(glassRows('nothing', 70, 0.45), null);
});

test('the volume and the steepest lean, as the engine counts them', () => {
  // A straight 20 mm radius from 100 mm to 200 mm: π r² h.
  const n = glassNumbers([[0, 20], [1, 20]], 200, 100);
  assert.ok(Math.abs(n.ml - (Math.PI * 400 * 100) / 1000) < 0.01, `${n.ml}`);
  assert.ok(n.lean < 1e-6);
  // A cone widening 1 mm a mm: 45°.
  const c = glassNumbers([[0, 1], [1, 101]], 100, 0);
  assert.ok(Math.abs(c.lean - 45) < 1, `${c.lean}`);
  // The Flute holds about 180 ml.
  const f = glassNumbers(glassRows('Flute', 70, 0.45), 220, 101.2);
  assert.ok(f.ml > 150 && f.ml < 220, `${f.ml}`);
});
