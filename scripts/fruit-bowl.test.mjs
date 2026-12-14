// The Fruit bowl (web/js/fruit-bowl.js, on the shared profile editor): the template it edits and
// the curve its editor draws, as the engine reads it (table_graph). The editor itself is drawn in
// the smoke test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { FRUIT_BOWL_PROJECTS, isFruitBowlProject } from '../web/js/fruit-bowl.js';
import { rowsOf } from '../web/js/profile-editor.js';
import { CoilCore } from '../web/js/coil-physics.js';

const template = readFileSync(new URL('../fixtures/templates/fruit-bowl.easycad', import.meta.url), 'utf8');

test('the template is the Fruit bowl, and its editor is for its profile', () => {
  const project = template.match(/^project "(.+)"/m)?.[1];
  assert.ok(isFruitBowlProject({ project }));
  assert.deepEqual(FRUIT_BOWL_PROJECTS, [project]);
  assert.ok(!isFruitBowlProject({ project: 'Coil' }));
  assert.match(template, /^param profile\s*=/m);
  assert.match(template, /^param max_overhang\s*=/m);
});

test('the drawn profile: foot, waist and dish, through every handle', () => {
  const rows = rowsOf(JSON.parse(template.match(/^param profile\s*=\s*(\[\[.+?\]\])/m)?.[1] ?? 'null'));
  const f = CoilCore.tableGraph(rows);
  for (const [u, r] of rows) assert.ok(Math.abs(f(u) - r) < 1e-9, `through (${u}, ${r})`);
  // The waist is the narrowest; the rim the widest.
  const rs = rows.map((r) => r[1]);
  assert.equal(Math.min(...rs), 27);
  assert.equal(rs[rs.length - 1], Math.max(...rs));
});
