// Tests for web/js/light2d.js (the plan's light: rays from the bulb through the shades) and the
// bulbs it starts from (web/js/fixture.js), run with `node --test scripts/` (CI does).

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { luminance, rgbOf, traceLight } from '../web/js/light2d.js';
import { BULBS, bulbEmitters, bulbProfile, bulbsFor, fixtureOf, fixtureOutline, socketOf, withBulb } from '../web/js/fixture.js';

const params = (values) => Object.entries(values).map(([name, value]) => ({ name, value }));

/** A straight wall at radius `r` from z0 to z1 (both sides of the axis: the tracer mirrors it). */
function tube(r, z0, z1, look = {}) {
  const points = [];
  for (let z = z0; z <= z1; z += 2) points.push([r, z]);
  return { part: look.part || 'tube', points, width: 1, rgb: look.rgb || [1, 1, 1], opacity: look.opacity ?? 0.5 };
}

const near = (a, b, tol = 1e-9) => Math.abs(a - b) <= tol;

test('with nothing round it, all the light leaves, a third or so each way by the ring it lights', () => {
  const { segments, out } = traceLight({ walls: [], emitters: [[0, 0]], rays: 360 });
  assert.equal(segments.length, 360);
  assert.ok(segments.every((s) => s.order === 0 && s.escaped && near(s.energy, 1)));
  assert.ok(near(out.lost, 0, 1e-9));
  assert.ok(near(out.down + out.side + out.up, 1, 1e-9));
  // Up and down alike; by the ring round the axis, sideways (60° either side) takes half.
  assert.ok(near(out.up, out.down, 1e-6));
  assert.ok(near(out.side, 0.5, 0.01), `side ${out.side}`);
});

test('a wall splits each ray: through it in its colour, back off it, the rest taken', () => {
  const amber = [1, 0.6, 0.1];
  const { segments } = traceLight({ walls: [tube(50, -200, 200, { rgb: amber, opacity: 0.3 })], emitters: [[0, 0]], rays: 8, depth: 1 });
  // A ray straight out to the right (the first of 8 is at 22.5°).
  const direct = segments.find((s) => s.order === 0 && s.x2 > 0 && s.y2 > 0);
  assert.ok(direct && !direct.escaped && near(direct.x2, 50, 1e-6));
  const after = segments.filter((s) => s.order === 1 && near(s.x1, direct.x2, 1e-6) && near(s.y1, direct.y2, 1e-6));
  const through = after.find((s) => !s.bounced);
  const back = after.find((s) => s.bounced);
  assert.ok(through && back, 'both a ray through and one back');
  // Through: 70 % of the light in amber; back: 30 % × amber × the albedo.
  assert.ok(near(through.energy, 0.7 * luminance(amber), 1e-9));
  assert.ok(back.energy < 0.3 * luminance(amber));
  assert.ok(through.rgb[0] === 1 && through.rgb[2] < 0.2, 'amber light: red up, blue down');
  // Back goes back towards the axis, through goes on outward.
  assert.ok(back.x2 < back.x1 && through.x2 > through.x1);
  // A ray through a wall doesn't meet that same wall again just past it.
  assert.ok(segments.filter((s) => s.order === 1).every((s) => Math.hypot(s.x2 - s.x1, s.y2 - s.y1) > 5));
});

test('a solid wall lets nothing through, a clear one lets nearly all', () => {
  const solid = traceLight({ walls: [tube(40, -500, 500, { opacity: 1 })], emitters: [[0, 0]], rays: 60, depth: 3 });
  assert.ok(!solid.segments.some((s) => s.order >= 1 && !s.bounced));
  const clear = traceLight({ walls: [tube(40, -500, 500, { opacity: 0.05 })], emitters: [[0, 0]], rays: 60, depth: 3 });
  assert.ok(clear.out.side > 0.9 * 0.5, `clear: ${JSON.stringify(clear.out)}`);
});

test('a dark wall takes more of the light than a white one', () => {
  const lostWith = (rgb) => traceLight({ walls: [tube(40, -40, 40, { rgb, opacity: 0.6 })], emitters: [[0, 0]], rays: 120 }).out.lost;
  assert.ok(lostWith([0.1, 0.1, 0.1]) > lostWith([1, 1, 1]) + 0.1);
});

test('the socket takes the light that reaches it; walls taken apart move with their part', () => {
  const socket = [[-20, 10], [20, 10], [20, 60], [-20, 60]];
  const { out } = traceLight({ walls: [], blockers: [socket], emitters: [[0, 0]], rays: 360 });
  assert.ok(out.lost > 0.05 && out.up < out.down, JSON.stringify(out));
  // A wall moved 1000 mm up is out of the way.
  const moved = traceLight({ walls: [tube(40, -40, 40, { part: 'a', opacity: 1 })], emitters: [[0, 0]], rays: 60, offsets: new Map([['a', 1000]]) });
  assert.ok(moved.segments.every((s) => s.order === 0 && s.escaped));
});

test('rays start where they leave the bulb’s glass', () => {
  const glass = [[-30, -30], [30, -30], [30, 30], [-30, 30]];
  const { segments } = traceLight({ walls: [], glass, emitters: [[0, 0]], rays: 12 });
  for (const s of segments) assert.ok(Math.max(Math.abs(s.x1), Math.abs(s.y1)) > 29.9);
});

test('colours: hex to RGB, and anything else grey', () => {
  assert.deepEqual(rgbOf('#ff8000').map((v) => Math.round(v * 255)), [255, 128, 0]);
  assert.deepEqual(rgbOf('nope'), [0.5, 0.5, 0.5]);
});

test('the bulbs: each socket takes its own, tubes slimmer than its pear', () => {
  for (const [id, b] of Object.entries(BULBS)) {
    assert.ok(['E27', 'E14'].includes(b.socket), id);
    assert.ok(b.glass > 0 && b.glassL > b.glass / 2, id);
  }
  const e27 = socketOf(params({ socket: 'E27' }));
  const e14 = socketOf(params({ socket: 'E14' }));
  assert.deepEqual(bulbsFor(e27), ['A60', 'T30', 'T38', 'T45']);
  assert.deepEqual(bulbsFor(e14), ['P45', 'T20', 'T25', 'T20L']);
  // Another socket's bulb, or none: its own.
  assert.equal(withBulb(e27, 'T20').bulb, 'A60');
  assert.equal(withBulb(e27, null).bulb, 'A60');
  const t38 = withBulb(e27, 'T38');
  assert.equal(t38.glass, 38);
  assert.equal(t38.glassL + 25, 126, 'T38: 38 × 126 mm');
  assert.ok(t38.glass < e27.body, 'a T38 is slimmer than the E27 holder');
  assert.ok(withBulb(e14, 'T20').glass < e14.body, 'a T20 is slimmer than the E14 holder');
});

test('a tube’s glass: its diameter all along, round at the end; its light along its length', () => {
  const f = withBulb(socketOf(params({ socket: 'E14' })), 'T20L');
  const profile = bulbProfile(f);
  assert.deepEqual(profile[0], [0, 0]);
  assert.deepEqual(profile.at(-1), [0, f.glassL]);
  assert.ok(Math.max(...profile.map((p) => p[0])) <= f.glass / 2 + 1e-9);
  // Its full diameter from just under the cap to where the round end starts (one straight run).
  const full = profile.filter(([r]) => near(r, f.glass / 2, 1e-9)).map(([, d]) => d);
  assert.ok(Math.min(...full) < 10 && Math.max(...full) >= f.glassL - f.glass / 2 - 1e-9, String(full));
  const lights = bulbEmitters(f);
  assert.ok(lights.length >= 5 && lights[0] < 30 && lights.at(-1) > f.glassL - 30);
  // A pear's light is one point, at its sphere's centre.
  assert.equal(bulbEmitters(socketOf(params({ socket: 'E27' }))).length, 1);
});

test('the fittings in the plan: the bulb chosen, its light on the axis inside the glass', () => {
  const points = [];
  for (let z = 0; z <= 40; z += 2.5) points.push([20, z]);
  for (let k = 1; k <= 20; k++) points.push([20 + 4 * k, 40 + 3 * k]);
  const parts = new Map([['main', { points, width: 4 }]]);
  const fx = fixtureOf(params({ socket: 'E27' }), parts, 'down', [], 'T30');
  assert.equal(fx.bulb, 'T30');
  const o = fixtureOutline(fx);
  const zs = o.bulb.map(([, z]) => z);
  for (const [r, z] of o.lights) {
    assert.equal(r, 0);
    assert.ok(z > Math.min(...zs) && z < Math.max(...zs));
  }
  // Traced: the light leaves the glass and goes on.
  const { segments } = traceLight({ walls: [], blockers: [o.socket, o.cap], glass: o.bulb, emitters: o.lights, up: [0, fx.up], rays: 120 });
  assert.ok(segments.length >= 100);
});
