// Tests for web/js/light2d.js (the plan's light: a picture of where the bulb's light goes through
// the shades) and the bulbs it comes from (web/js/fixture.js), run with `node --test scripts/`
// (CI does).

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { exposureOf, lightPicture, luminance, makeLight, rgbOf, simulateLight } from '../web/js/light2d.js';
import { BULBS, bulbProfile, bulbsFor, fixtureOf, fixtureOutline, socketOf, withBulb } from '../web/js/fixture.js';

const params = (values) => Object.entries(values).map(([name, value]) => ({ name, value }));

/** A straight wall at radius `r` from z0 to z1 (both sides of the axis: the light mirrors it). */
function tube(r, z0, z1, look = {}) {
  const points = [];
  for (let z = z0; z <= z1; z += 2) points.push([r, z]);
  return { part: look.part || 'tube', points, width: 1, rgb: look.rgb || [1, 1, 1], opacity: look.opacity ?? 0.5, rough: look.rough ?? 0.5 };
}

/** A small round glass round (0, 0): its profile, one side, from the top to the bottom. */
const ball = Array.from({ length: 17 }, (_, i) => [10 * Math.sin((Math.PI * i) / 16), 10 * Math.cos((Math.PI * i) / 16)]);

const BOX = [-200, -200, 200, 200];
const scene = (more = {}) => ({ walls: [], glow: ball, box: BOX, ...more });

/** The light (all of it, per particle) in the cells of a grid within a box of the plane. */
function lightIn(res, [x0, y0, x1, y1], orders = [0, 1, 2, 3]) {
  const cell = (res.box[2] - res.box[0]) / res.nx;
  let sum = 0;
  for (let j = 0; j < res.ny; j++) {
    const y = res.box[3] - (j + 0.5) * cell;
    if (y < y0 || y > y1) continue;
    for (let i = 0; i < res.nx; i++) {
      const x = res.box[0] + (i + 0.5) * cell;
      if (x < x0 || x > x1) continue;
      for (const o of orders) {
        const k = 3 * (j * res.nx + i);
        sum += luminance([res.orders[o][k], res.orders[o][k + 1], res.orders[o][k + 2]]);
      }
    }
  }
  return sum / Math.max(1, res.photons);
}

test('with nothing round it, all the light leaves, about as much up as down', () => {
  const { out, photons, orders } = simulateLight(scene(), 8000);
  assert.equal(photons, 8000);
  assert.ok(Math.abs(out.down + out.side + out.up - 1) < 1e-9 && out.lost < 1e-9, JSON.stringify(out));
  assert.ok(Math.abs(out.up - out.down) < 0.05, JSON.stringify(out));
  // All of it direct light.
  assert.ok(orders[1].every((v) => v === 0));
});

test('traced in 3D: in the open the light falls off as the distance squared', () => {
  const res = simulateLight(scene(), 60000);
  // Beside the bulb, at 50 and 100 mm out (cells of the cut, each the light in its ring).
  const near = lightIn(res, [45, -5, 55, 5]);
  const far = lightIn(res, [95, -5, 105, 5]);
  assert.ok(near / far > 3.2 && near / far < 5, `${near / far}`);
});

test('the column on the axis is lit as the ones beside it (no dark line down the middle)', () => {
  const res = simulateLight(scene(), 200000);
  const cell = (res.box[2] - res.box[0]) / res.nx;
  // Below the bulb, in the open: the axis's own column against the next few out.
  const axis = lightIn(res, [0, -160, cell, -40]);
  const beside = lightIn(res, [cell, -160, 5 * cell, -40]) / 4;
  assert.ok(axis / beside > 0.8 && axis / beside < 1.25, `${axis / beside}`);
});

test('the same scene makes the same picture; another seed nearly the same', () => {
  const a = simulateLight(scene({ walls: [tube(50, -100, 100)] }), 3000);
  const b = simulateLight(scene({ walls: [tube(50, -100, 100)] }), 3000);
  assert.deepEqual(a.out, b.out);
  assert.deepEqual([...a.orders[1]], [...b.orders[1]]);
  const c = simulateLight(scene({ walls: [tube(50, -100, 100)], seed: 7 }), 20000);
  const d = simulateLight(scene({ walls: [tube(50, -100, 100)] }), 20000);
  assert.ok(Math.abs(c.out.side - d.out.side) < 0.03, `${c.out.side} ${d.out.side}`);
});

test('the light comes from all over a bulb’s glass, a pear’s and a tube’s alike', () => {
  for (const bulb of ['A60', 'T30']) {
    const fx = fixtureOf(params({ socket: 'E27' }), new Map(), 'down', [], bulb);
    const o = fixtureOutline(fx);
    const zs = o.glow.map(([, z]) => z);
    const [lo, hi] = [Math.min(...zs), Math.max(...zs)];
    const res = simulateLight({ walls: [], glow: o.glow, up: [0, fx.up], box: [-150, lo - 150, 150, hi + 150] }, 20000);
    // Just outside the glass, by its top half and its bottom half: lit alike (within a factor 2.5).
    const R = Math.max(...o.glow.map(([r]) => r));
    const mid = (lo + hi) / 2;
    const upper = lightIn(res, [R + 2, mid, R + 12, hi]);
    const lower = lightIn(res, [R + 2, lo + 10, R + 12, mid]);
    assert.ok(upper > 0 && lower > 0 && upper / lower < 2.5 && lower / upper < 2.5, `${bulb}: ${upper} ${lower}`);
  }
});

test('a wall: what it lets through goes on in its colour, what it doesn’t comes back', () => {
  const amber = [1, 0.6, 0.1];
  const res = simulateLight(scene({ walls: [tube(50, -500, 500, { rgb: amber, opacity: 0.4 })] }), 20000);
  // Past the wall: light after one wall, amber (red up, blue down).
  const past = [0, 1, 2].map((c) => {
    let sum = 0;
    for (let k = c; k < res.orders[1].length; k += 3) sum += res.orders[1][k];
    return sum;
  });
  assert.ok(past[0] > 0 && past[2] < 0.2 * past[0], String(past));
  // Inside it light comes back off the wall (light after one wall on the bulb's side).
  assert.ok(lightIn(res, [15, -40, 45, 40], [1]) > 0);
  assert.ok(lightIn(res, [60, -40, 120, 40], [1]) > 0);
});

test('a solid wall lets nothing through, a clear one nearly all; a dark one takes more', () => {
  const solid = simulateLight(scene({ walls: [tube(40, -2000, 2000, { opacity: 1 })], box: [-3000, -3000, 3000, 3000] }), 6000);
  // (What leaves goes out at the tube's far ends, bounced along it.)
  assert.ok(solid.out.side < 0.005 && solid.out.lost > 0.95, JSON.stringify(solid.out));
  const clear = simulateLight(scene({ walls: [tube(40, -2000, 2000, { opacity: 0.02 })], box: [-3000, -3000, 3000, 3000] }), 6000);
  assert.ok(clear.out.lost < 0.08, JSON.stringify(clear.out));
  const lostWith = (rgb) => simulateLight(scene({ walls: [tube(40, -40, 40, { rgb, opacity: 0.6 })] }), 6000).out.lost;
  assert.ok(lostWith([0.1, 0.1, 0.1]) > lostWith([1, 1, 1]) + 0.1);
});

test('a rough wall spreads the light it lets through more than a glossy one', () => {
  // The bulb's light, nearly straight up by the time it's far from it, through a small sheet: how
  // much of what's past it still goes straight on.
  const sheet = (rough) => {
    const points = [];
    for (let r = 0; r <= 30; r += 1) points.push([r, 150]);
    return { part: 'sheet', points, width: 1, rgb: [1, 1, 1], opacity: 0.3, rough };
  };
  const straight = (rough) => {
    const res = simulateLight(scene({ walls: [sheet(rough)], box: [-300, -300, 300, 300] }), 20000);
    return lightIn(res, [-20, 240, 20, 290], [1]) / lightIn(res, [-290, 160, 290, 290], [1]);
  };
  assert.ok(straight(0) > straight(1) * 1.5, `${straight(0)} ${straight(1)}`);
});

test('the socket takes the light that reaches it; walls taken apart move with their part', () => {
  const socket = [[-20, 12], [20, 12], [20, 60], [-20, 60]];
  const { out } = simulateLight(scene({ blockers: [socket] }), 8000);
  assert.ok(out.lost > 0.05 && out.up < out.down, JSON.stringify(out));
  // A wall moved 1000 mm up is out of the picture's way (only light going nearly straight up meets it).
  const moved = simulateLight(scene({ walls: [tube(40, -40, 40, { part: 'a', opacity: 1 })], offsets: [['a', 1000]] }), 3000);
  assert.ok(moved.orders[1].every((v) => v === 0) && moved.out.lost < 0.01);
});

test('batches add up: more of them, the same light, less noise', () => {
  const sim = makeLight(scene({ walls: [tube(50, -100, 100)] }));
  sim.run(2000);
  const a = sim.result();
  assert.equal(a.photons, 2000);
  const sideA = a.out.side;
  sim.run(2000);
  const b = sim.result();
  assert.equal(b.photons, 4000);
  assert.ok(Math.abs(b.out.side - sideA) < 0.1);
});

test('the picture: the orders shown, mirrored, dark where there’s no light, the box’s edge faded', () => {
  const res = simulateLight(scene({ walls: [tube(50, -100, 100, { opacity: 0.5 })] }), 8000);
  const e = exposureOf(res);
  assert.ok(e > 0 && Number.isFinite(e));
  const pic = lightPicture(res, [0, 1, 2, 3], e, [6, 7, 10]);
  assert.equal(pic.width, res.nx);
  assert.equal(pic.height, res.ny);
  assert.equal(pic.data.length, res.nx * res.ny * 4);
  const at = (i, j) => [...pic.data.slice(4 * (j * pic.width + i), 4 * (j * pic.width + i) + 4)];
  // The corner: the dark ground.
  assert.deepEqual(at(0, 0), [6, 7, 10, 255]);
  // Mirrored across the axis.
  const j = Math.floor(pic.height / 2) + 20;
  const i = Math.floor(pic.width / 2) + 30;
  const m = pic.width - 1 - i;
  for (let c = 0; c < 3; c++) assert.ok(Math.abs(at(i, j)[c] - at(m, j)[c]) <= 2, `${at(i, j)} ${at(m, j)}`);
  // Next to the bulb: bright.
  assert.ok(at(Math.floor(pic.width / 2) + 8, Math.floor(pic.height / 2))[0] > 150);
  // The direct light alone: no brighter anywhere than all of it.
  const direct = lightPicture(res, [0], e);
  for (let k = 0; k < pic.data.length; k += 4) assert.ok(direct.data[k] <= pic.data[k] + 1);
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

test('a tube’s glass: its diameter all along, round at the end', () => {
  const f = withBulb(socketOf(params({ socket: 'E14' })), 'T20L');
  const profile = bulbProfile(f);
  assert.deepEqual(profile[0], [0, 0]);
  assert.deepEqual(profile.at(-1), [0, f.glassL]);
  assert.ok(Math.max(...profile.map((p) => p[0])) <= f.glass / 2 + 1e-9);
  // Its full diameter from just under the cap to where the round end starts (one straight run).
  const full = profile.filter(([r]) => Math.abs(r - f.glass / 2) < 1e-9).map(([, d]) => d);
  assert.ok(Math.min(...full) < 10 && Math.max(...full) >= f.glassL - f.glass / 2 - 1e-9, String(full));
});

test('the fittings in the plan: the bulb chosen, its glass glowing; the light round the shade', () => {
  const points = [];
  for (let z = 0; z <= 40; z += 2.5) points.push([20, z]);
  for (let k = 1; k <= 20; k++) points.push([20 + 4 * k, 40 + 3 * k]);
  const parts = new Map([['main', { points, width: 4 }]]);
  const fx = fixtureOf(params({ socket: 'E27' }), parts, 'down', [], 'T30');
  assert.equal(fx.bulb, 'T30');
  const o = fixtureOutline(fx);
  // The glow: the bulb's glass, one side, from the cap to the tip on the axis.
  assert.ok(o.glow.every(([r]) => r >= 0));
  assert.equal(o.glow.at(-1)[0], 0);
  assert.equal(o.glow.length, bulbProfile(fx).length - 1);
  const res = simulateLight({ walls: [{ part: 'main', points, width: 4, rgb: [1, 1, 1], opacity: 0.5 }], blockers: [o.socket, o.cap], glow: o.glow, up: [0, fx.up], box: [-300, -300, 300, 300] }, 5000);
  assert.ok(res.out.lost > 0 && res.out.lost < 1);
  assert.ok(res.orders[1].some((v) => v > 0));
});
