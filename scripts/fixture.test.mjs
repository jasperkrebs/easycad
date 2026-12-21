// Tests for web/js/fixture.js (the lamp's fittings for the view, the plan and the render), run
// with `node --test scripts/` (CI does): the standard sizes, where the socket goes on the shade
// and which way the project hangs, the outlines, and the render settings read back safely.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { touching } from '../web/js/wall.js';
import { PLASTICS, cleanMaterial, materialValues, physicalOf } from '../web/js/materials.js';
import { FITTINGS, RENDER_DEFAULTS, WIRELESS, bulbProfile, cleanRender, fixtureOf, fixtureOutline, kelvinColor, socketOf, socketProfile, wirelessKit } from '../web/js/fixture.js';

const params = (values) => Object.entries(values).map(([name, value]) => ({ name, value }));

/** A shade's (radius, z) points: a straight start at `r` from z0 for `throat` mm, then out to 80 mm going `dir`. */
function shade(r, throat, dir = 1, z0 = 0, width = 6) {
  const points = [];
  for (let z = 0; z <= throat; z += 2.5) points.push([r, z0 + dir * z]);
  for (let k = 1; k <= 20; k++) points.push([r + 4 * k, z0 + dir * (throat + 3 * k)]);
  return new Map([['main', { points, width }]]);
}

test('the standard fittings: E27 takes the A60 pear, E14 the P45 round', () => {
  assert.equal(socketOf(params({ socket: 'E27' })).bulb, 'A60');
  assert.equal(socketOf(params({ socket: 'E14' })).bulb, 'P45');
  assert.equal(FITTINGS.E27.glass, 60);
  assert.equal(FITTINGS.E14.glass, 45);
  // A60: about 108 mm with its cap; P45: about 80 mm.
  assert.ok(Math.abs(FITTINGS.E27.glassL + 25 - 108) < 3);
  assert.ok(Math.abs(FITTINGS.E14.glassL + 22 - 80) < 3);
  assert.equal(socketOf(params({ shape: 'cone' })), null, 'no socket setting: no fittings');
});

test('a custom socket takes its own diameter and height', () => {
  const lamp = socketOf(params({ socket: 'custom', thread_d: 52 }));
  assert.equal(lamp.body, 52);
  assert.equal(lamp.bulb, 'A60');
  const pendant = socketOf(params({ socket: 'custom', socket_d: 30, socket_h: 70 }));
  assert.equal(pendant.body, 30);
  assert.equal(pendant.height, 70);
  assert.equal(pendant.bulb, 'P45');
});

test("the socket sits on the straight start; hung down, its face at the start's lower end", () => {
  // The shade prints throat down and opens upward (as both templates do by default).
  const parts = shade(23, 20);
  const down = fixtureOf(params({ socket: 'E27' }), parts, 'down');
  // Hanging down, the project is turned over: its +z points down, the face at the throat's top.
  assert.equal(down.flipped, true);
  assert.equal(down.up, -1);
  assert.equal(down.face, 20);
  assert.equal(down.part, 'main');
  const up = fixtureOf(params({ socket: 'E27' }), parts, 'up');
  assert.equal(up.flipped, false);
  assert.equal(up.up, 1);
  assert.equal(up.face, 0);
});

test('a shade that already goes down hangs as it is', () => {
  const parts = shade(23, 20, -1);
  const fx = fixtureOf(params({ socket: 'E27' }), parts, 'down');
  assert.equal(fx.flipped, false);
  assert.equal(fx.face, -20);
});

test("on the socket, the first shade's `along` moves the holder back inside its start", () => {
  // A standing lamp's stem: 150 mm of straight start going down from z 150 (the bell below).
  const parts = shade(17, 150, -1, 150);
  const at = (along) => fixtureOf(params({ socket: 'E14', 'main.mount': 'on_socket', 'main.along': along }), parts, 'down');
  // Where the start opens out (z 0), the bulb below it, as before.
  assert.equal(at(0).face, 0);
  // 109 mm back: the 41 mm thread at the top of the stem, the bulb hanging down inside it.
  assert.equal(at(109).face, 109);
  assert.equal(at(109).up, 1);
  // A shade on another shade is no holder: its `along` doesn't move the fittings.
  const other = fixtureOf(params({ socket: 'E14', 'main.mount': 'cone.start_out', 'main.along': 50 }), parts, 'down');
  assert.equal(other.face, 0);
});

test("the shade's own straight start (its port) places the holder, whatever else lies at its radius", () => {
  // The stem as above, and a closed end's disc at the bottom passing the body's radius.
  const parts = shade(17, 150, -1, 150);
  parts.get('main').points.push([17, -90], [16, -90], [18, -90]);
  const ports = [{ name: 'main.start_out', value: [23, 150, -1, 150, 0, 1] }];
  const fx = (along) => fixtureOf(params({ socket: 'E14', 'main.mount': 'on_socket', 'main.along': along }), parts, 'down', ports);
  assert.equal(fx(0).face, 0, 'where the stem opens out, not at the disc');
  assert.equal(fx(109).face, 109);
});

test('a lamp resting on the holder gives its place itself (its `holder` port), however it hangs', () => {
  // A disc passes the body's radius high up; the holder hangs under it, its face 55 mm lower.
  const parts = new Map([['cap', { points: [[11, 200], [17, 200], [23, 200], [29, 200], [40, 190]], width: 6 }]]);
  const ports = [{ name: 'holder', value: [142.5, 1] }];
  for (const hang of ['down', 'up']) {
    const fx = fixtureOf(params({ socket: 'E27' }), parts, hang, ports, 'T30');
    assert.equal(fx.face, 142.5);
    assert.equal(fx.up, 1);
    assert.equal(fx.flipped, false);
    assert.equal(fx.bulb, 'T30');
    assert.equal(fx.rests, true);
  }
});

test('another shade further out on the start is not taken for the throat', () => {
  const parts = shade(23, 20);
  // A second shade screwed onto the first one's outside, a line and a half further out.
  parts.set('outer', { points: [[32, 0], [32, 10], [32, 20], [32, 30], [32, 40], [32, 50]], width: 6 });
  assert.equal(fixtureOf(params({ socket: 'E27' }), parts).part, 'main');
});

test('the outlines: closed profiles that start and end on the axis, the bulb below the socket', () => {
  for (const kind of ['E27', 'E14']) {
    const f = socketOf(params({ socket: kind }));
    for (const profile of [bulbProfile(f), socketProfile(f)]) {
      assert.equal(profile[0][0], 0);
      assert.equal(profile[profile.length - 1][0], 0);
      for (const [r, z] of profile) assert.ok(Number.isFinite(r) && Number.isFinite(z) && r >= 0);
    }
    const widest = Math.max(...bulbProfile(f).map(([r]) => r));
    assert.ok(Math.abs(2 * widest - f.glass) < 0.5, `${kind}: the glass is ${f.glass} mm across`);
    const fx = { ...f, face: 10, up: 1, flipped: false, part: null };
    const o = fixtureOutline(fx);
    assert.ok(Math.max(...o.bulb.map(([, z]) => z)) <= 10, 'the bulb hangs below the face');
    assert.ok(Math.min(...o.socket.map(([, z]) => z)) >= 10 - 1e-9, 'the holder rises from the face');
    assert.ok(o.cable.every((edge) => edge[1][1] > edge[0][1]), 'the cable goes up');
  }
});

test('colour temperature: warm is red-heavy, daylight near white', () => {
  const [r, g, b] = kelvinColor(2700);
  assert.equal(r, 1);
  assert.ok(g < 0.8 && b < 0.5);
  const day = kelvinColor(6500);
  assert.ok(day.every((v) => v > 0.9));
});

test('render settings read back safely', () => {
  assert.deepEqual(cleanRender(null), RENDER_DEFAULTS);
  assert.deepEqual(cleanRender('nonsense'), RENDER_DEFAULTS);
  // An older file's settings (samples, scale, matte) just fall away.
  const r = cleanRender({ light: false, lumens: 1e9, samples: 'x', room: -1, scale: 2, matte: 0.5 });
  assert.equal(r.light, false);
  assert.equal(r.lumens, 5000);
  assert.equal(r.room, 0);
  assert.equal('scale' in r || 'samples' in r || 'matte' in r, false);
  assert.deepEqual(r.final, RENDER_DEFAULTS.final);
  const q = cleanRender({ preview: { size: 99999, samples: 0 }, wall: { on: true, distance: -5 }, camera: { view: 'below', lens: 85, position: [1, 2, 3], target: [0, 0, 'x'] }, surface: 'red' });
  assert.deepEqual(q.preview, { size: 4096, samples: 1 });
  assert.deepEqual(q.wall, { on: true, distance: -5, from: 'axis' }, 'the wall may cut through the lamp');
  assert.equal(q.camera.view, 'below');
  assert.equal(q.camera.lens, 85);
  assert.equal(q.camera.position, null, 'a camera without a target is no camera');
  assert.equal(q.surface, RENDER_DEFAULTS.surface);
  const c = cleanRender({ camera: { position: [0.1, 0.2, 0.9], target: [0, 0.1, 0] } });
  assert.deepEqual(c.camera.position, [0.1, 0.2, 0.9]);
});

test("plastics: a part's material reads back safely and overrides its plastic", () => {
  assert.deepEqual(cleanMaterial(null), { plastic: 'pla' });
  assert.deepEqual(cleanMaterial({ plastic: 'nylon-unknown', roughness: 5, ior: 'x' }), { plastic: 'pla', roughness: 1 });
  const v = materialValues({ plastic: 'petg', roughness: 0.3 });
  assert.equal(v.roughness, 0.3);
  assert.equal(v.ior, PLASTICS.petg.ior);
  for (const [key, p] of Object.entries(PLASTICS)) {
    assert.ok(p.label && p.ior >= 1.3 && p.ior <= 1.7 && p.depth > 0, key);
  }
});

test('a look on the physical material: solid bounces, see-through transmits and tints over its depth', () => {
  const solid = physicalOf({ color: '#ffffff', opacity: 1, material: { plastic: 'pla' } });
  assert.equal(solid.transmission, 0);
  assert.equal(solid.thickness, 0);
  assert.equal(solid.attenuationDistance, Infinity);
  const clear = physicalOf({ color: '#e0f0ff', opacity: 0.25, material: { plastic: 'pc' } });
  assert.equal(clear.transmission, 0.75);
  assert.equal(clear.thickness, 1);
  assert.ok(Math.abs(clear.attenuationDistance - PLASTICS.pc.depth / 1000) < 1e-12);
  assert.equal(clear.ior, PLASTICS.pc.ior);
  assert.equal(physicalOf({ color: 'bad', opacity: 1 }).color, '#f2f2f2');
});

test('a vase wall: each turn sits on the one below, the first has nothing under it, the last nothing over it', () => {
  // Three turns of a helix, 2 mm a turn, 24 points a turn, 4 mm beads.
  const pts = [];
  const per = 24;
  for (let k = 0; k <= 3 * per; k++) {
    const a = (2 * Math.PI * k) / per;
    pts.push(50 * Math.cos(a), 50 * Math.sin(a), 2 + (2 * k) / per);
  }
  const n = pts.length / 3;
  const widths = new Float32Array(n).fill(4);
  widths[0] = 0;
  const heights = new Float32Array(n).fill(2);
  const { above, below } = touching(pts, widths, heights);
  assert.equal(below[per / 2], 0, 'the first turn sits on the bed');
  assert.equal(above[per / 2], 1);
  assert.equal(below[per + per / 2], 1);
  assert.equal(above[per + per / 2], 1);
  assert.equal(above[2 * per + per / 2], 0, 'nothing on the last turn');
  assert.equal(below[2 * per + per / 2], 1);
  // A turn stepped out by more than half a bead doesn't sit on the one below.
  const out = pts.slice();
  for (let k = 2 * per + 1; k < n; k++) {
    out[3 * k] *= 60 / 50;
    out[3 * k + 1] *= 60 / 50;
  }
  assert.equal(touching(out, widths, heights).below[2 * per + per / 2], 0);
});

test('a sloping wall: where the turns above and below sit across (their flat faces cover only part)', () => {
  // Turns stepping out 2 mm each (a cone at 45°, 2 mm layers), 6 mm beads: the flat faces are
  // 4 mm long (6 − 2), the bead above covers its turn's top from 2 − 2 = 0 mm across out to the edge.
  const pts = [];
  const per = 48;
  for (let k = 0; k <= 4 * per; k++) {
    const a = (2 * Math.PI * k) / per;
    const r = 50 + (2 * k) / per;
    pts.push(r * Math.cos(a), r * Math.sin(a), 2 + (2 * k) / per);
  }
  const n = pts.length / 3;
  const widths = new Float32Array(n).fill(6);
  widths[0] = 0;
  const heights = new Float32Array(n).fill(2);
  const { above, aboveAt, belowAt } = touching(pts, widths, heights);
  const i = per + per / 4;
  assert.equal(above[i], 1, 'steps of a third of a bead still touch');
  const [x, y] = [pts[3 * i], pts[3 * i + 1]];
  const outward = (at) => (at[4 * i] * x + at[4 * i + 1] * y) / Math.hypot(x, y);
  assert.ok(Math.abs(outward(aboveAt) - 2) < 0.1, `the turn above sits 2 mm out (${outward(aboveAt)})`);
  assert.ok(Math.abs(outward(belowAt) + 2) < 0.1, `the turn below 2 mm in (${outward(belowAt)})`);
  assert.ok(Math.abs(aboveAt[4 * i + 3] - 2) < 1e-6, 'its flat face: half of 4 mm');
});

test("the socket's thread: the recipes' pitch, crests at the body, right-handed, fading out at its ends", async () => {
  const { socketThread, threadRadius, socketSection } = await import('../web/js/fixture.js');
  const e27 = socketOf(params({ socket: 'E27' }));
  const e14 = socketOf(params({ socket: 'E14' }));
  assert.equal(e27.pitch, 2.5);
  assert.equal(e14.pitch, 2);
  assert.equal(socketOf(params({ socket: 'custom', thread_d: 50, thread_pitch: 3 })).pitch, 3);
  assert.equal(socketOf(params({ socket: 'custom', socket_d: 40, socket_pitch: 2.2 })).pitch, 2.2);
  const t = socketThread(e27);
  assert.equal(t.crest, 20, 'the crests are the body (the shade thread) diameter');
  assert.ok(t.depth > 0.5 && t.depth < 2);
  // Mid-way up: a crest every pitch at one angle, a root half a pitch on.
  const mid = t.z0 + 8 * t.pitch;
  assert.ok(Math.abs(threadRadius(t, 0, mid) - t.crest) < 1e-9);
  assert.ok(Math.abs(threadRadius(t, 0, mid + t.pitch / 2) - t.root) < 1e-9);
  // Right-handed: a quarter turn on (counter-clockwise from above), the crest is a quarter pitch up.
  assert.ok(Math.abs(threadRadius(t, Math.PI / 2, mid + t.pitch / 4) - t.crest) < 1e-9);
  // It fades to the root at both ends, where it meets the body.
  assert.ok(Math.abs(threadRadius(t, 0, t.z0) - t.root) < 1e-9);
  assert.ok(Math.abs(threadRadius(t, 0, t.z1) - t.root) < 1e-9);
  // The section: still closed on the axis, with teeth (a crest a pitch).
  const section = socketSection(e27, 0);
  assert.equal(section[0][0], 0);
  assert.equal(section[section.length - 1][0], 0);
  const crests = section.filter(([r, z]) => z > t.z0 + t.pitch && z < t.z1 - t.pitch && r > t.crest - 0.05).length;
  assert.ok(crests >= Math.floor((t.z1 - t.z0) / t.pitch) - 3, `${crests} crests`);
  // The plan's outline shows them.
  const fx = { ...e27, face: 0, up: 1, flipped: false, part: null };
  assert.ok(fixtureOutline(fx).socket.length > 100);
});

test('taken apart, top to bottom as it hangs: socket, shades, bulb, each clear of the shades', async () => {
  const { fixtureTakenOut, partsExtent } = await import('../web/js/fixture.js');
  // Two shades hanging down from the socket (the recipe's +z up, not turned over): the main one
  // on the socket, z 0 down to -140, and one taken apart further down, -200 to -400.
  const parts = new Map([
    ['main', { points: [[23, 0], [23, -60], [80, -140]], width: 6 }],
    ['cone', { points: [[30, 0], [200, -200]], width: 6 }],
  ]);
  const extent = partsExtent(parts, new Map([['cone', -200]]));
  assert.deepEqual(extent, [-400, 0]);
  const fx = { ...socketOf(params({ socket: 'E27' })), face: -60, up: 1, flipped: false, part: 'main', throat: 60, shadesBelow: true };
  assert.equal(fixtureTakenOut(fx, 0, extent).bulbDrop, 0, 'together: as it is');
  const out = fixtureTakenOut(fx, 1, extent);
  // The socket's face 20 mm above the highest shade; the whole bulb (its cap) 20 mm below the lowest.
  assert.equal(out.face, 20);
  // (The bulb's screw cap reaches 17 + 3.5 mm above where the glass meets it, the face screwed in.)
  assert.equal(out.face - out.bulbDrop + 20.5, -420);
  // Half way: half as far.
  const half = fixtureTakenOut(fx, 0.5, extent);
  assert.equal(half.face, -20);
  // Turned over (the recipe's +z down as it hangs), the same in its frame.
  const flipped = { ...fx, face: 60, up: -1 };
  const outFlipped = fixtureTakenOut(flipped, 1, [0, 400]);
  assert.equal(outFlipped.face, -20);
  assert.equal(outFlipped.face * -1 - outFlipped.bulbDrop + 20.5, -420);
});

test('the thread runs the whole body: a shade can sit anywhere along it', async () => {
  const { socketThread } = await import('../web/js/fixture.js');
  const f = socketOf(params({ socket: 'E27' }));
  const t = socketThread(f);
  assert.ok(t.z0 <= 2 && t.z1 >= f.height - 2, `${t.z0}..${t.z1} of ${f.height}`);
});

test("the bulb's Edison screw: the standard pitch, crests at the cap, inside the holder when screwed in", async () => {
  const { capThread, capSection, threadRadius } = await import('../web/js/fixture.js');
  const e27 = socketOf(params({ socket: 'E27' }));
  const e14 = socketOf(params({ socket: 'E14' }));
  const t27 = capThread(e27);
  assert.ok(Math.abs(t27.pitch - 25.4 / 7) < 0.01, 'E27: 7 turns an inch');
  assert.ok(Math.abs(capThread(e14).pitch - 25.4 / 9) < 0.01, 'E14: 9 turns an inch');
  assert.equal(t27.crest, e27.cap / 2);
  // From the glass's top (just below the face) up into the holder, inside its body.
  assert.equal(t27.z0, -3);
  assert.ok(t27.z1 > 10 && t27.z1 < e27.height);
  assert.ok(t27.crest < socketOf(params({ socket: 'E27' })).body / 2);
  const mid = t27.z0 + 3 * t27.pitch;
  assert.ok(Math.abs(threadRadius(t27, 0, mid) - t27.crest) < 1e-9);
  const section = capSection(e27, 0);
  assert.equal(section[0][0], 0);
  assert.equal(section[section.length - 1][0], 0);
  assert.ok(Math.max(...section.map(([, z]) => z)) > t27.z1, 'the insulator and contact on top');
});

test('the wall can cut through the lamp: 0 through its axis, less in front; the floor and ceiling not', () => {
  const r = cleanRender({ wall: { on: true, distance: -120 }, floor: { on: true, distance: -50 }, ceiling: { on: true, distance: -10 } });
  assert.deepEqual(r.wall, { on: true, distance: -120, from: 'axis' });
  assert.equal(r.floor.distance, 0);
  assert.equal(r.ceiling.distance, 0);
  assert.equal(cleanRender({ wall: { on: true, distance: -9999 } }).wall.distance, -1000);
});

test("the Render's wall measured from the lamp's back: kept; anything else is from the axis", () => {
  assert.equal(cleanRender({}).wall.from, 'axis');
  assert.deepEqual(cleanRender({ wall: { on: true, distance: 20, from: 'back' } }).wall, { on: true, distance: 20, from: 'back' });
  assert.equal(cleanRender({ wall: { on: true, distance: 20, from: 'front' } }).wall.from, 'axis');
});

test('a wall sliced along the surface: the turns sit on each other along the wall, not straight up', () => {
  // A cone 65° from upright, each turn 2 mm on along the wall (its up), 5 mm beads.
  const pts = [];
  const ups = [];
  const per = 48;
  const [s, c] = [Math.sin((65 * Math.PI) / 180), Math.cos((65 * Math.PI) / 180)];
  for (let k = 0; k <= 4 * per; k++) {
    const a = (2 * Math.PI * k) / per;
    const along = (2 * k) / per;
    const r = 50 + along * s;
    pts.push(r * Math.cos(a), r * Math.sin(a), 2 + along * c);
    ups.push(s * Math.cos(a), s * Math.sin(a), c);
  }
  const n = pts.length / 3;
  const widths = new Float32Array(n).fill(5);
  widths[0] = 0;
  const heights = new Float32Array(n).fill(2);
  const i = 2 * per;
  assert.equal(touching(pts, widths, heights).above[i], 0, 'straight up, there is no turn one layer up');
  const t = touching(pts, widths, heights, ups);
  assert.equal(t.above[i], 1);
  assert.equal(t.below[i], 1);
  assert.ok(Math.hypot(t.aboveAt[4 * i], t.aboveAt[4 * i + 1], t.aboveAt[4 * i + 2]) < 0.1, 'right on top of it, along the wall');
});

test("the Render's batch: next names, file names that sort together, a setup's line", async () => {
  const { nextBatchName, batchFileName, batchLine } = await import('../web/js/batch.js');
  const { CAMERA_VIEWS } = await import('../web/js/fixture.js');
  assert.equal(nextBatchName([]), '1');
  assert.equal(nextBatchName([{ name: '1' }, { name: 'side' }, { name: '3' }]), '2');
  const at = new Date(2026, 10, 27, 22, 5);
  assert.equal(batchFileName(at, 'side, wall', 'rendered'), 'batch-2026-11-27-2205-side, wall.png');
  assert.equal(batchFileName(at, 'a/b:c', 'denoised'), 'batch-2026-11-27-2205-a-b-c-denoised.png');
  assert.equal(batchFileName(at, '  ', 'rendered'), 'batch-2026-11-27-2205-render.png');
  assert.equal(batchLine({ project: 'Lamp', render: { final: { size: 3000, samples: 500 }, light: false, camera: { view: 'top' } } }, CAMERA_VIEWS), 'Lamp · 3000 px · 500 spp · light off · Top');
});

test('the denoiser: fireflies brought down (edges kept), what it took away added back as asked', async () => {
  const { tameFireflies, takenDetail, blendDenoised } = await import('../web/js/denoise-prep.js');
  // 5 × 5 grey at 1, a firefly of 50 in the middle; a bright bulb edge (the right two columns at 20).
  const w = 5;
  const h = 5;
  const c = new Float32Array(w * h * 4);
  for (let p = 0; p < w * h; p++) c.set([1, 1, 1, 1], 4 * p);
  c.set([50, 50, 50, 1], 4 * (2 * w + 2));
  for (let y = 0; y < h; y++) for (const x of [3, 4]) c.set([20, 20, 20, 1], 4 * (y * w + x));
  c.set([50, 50, 50, 1], 4 * (2 * w + 1));
  const tamed = tameFireflies(c, w, h);
  assert.equal(tamed, 1, 'the speck beside the edge only (its second-brightest neighbour is 1)');
  assert.ok(Math.abs(c[4 * (2 * w + 1)] - 4) < 1e-5, 'down to 4 × that neighbour');
  assert.equal(c[4 * (2 * w + 3)], 20, 'the edge stays');
  // Detail: a line the network took away comes back, smoothed, by `detail`.
  const raw = new Float32Array(16 * 4).fill(1);
  const den = new Float32Array(16 * 4).fill(1);
  for (let x = 0; x < 4; x++) raw.set([2, 2, 2, 1], 4 * (1 * 4 + x));
  const taken = takenDetail(raw, den, 4, 4);
  assert.ok(taken[4 * 4] > taken[0] && taken[4 * 4] < 1, 'the line, spread over its neighbours');
  assert.equal(taken[3], 0, 'alpha not');
  const out = new Float32Array(raw.length);
  blendDenoised(out, raw, den, taken, 1, 0);
  assert.deepEqual([...out], [...den], 'all denoised, no detail: the denoised picture');
  blendDenoised(out, raw, den, taken, 1, 1);
  assert.ok(Math.abs(out[4 * 4] - (1 + taken[4 * 4])) < 1e-6);
  blendDenoised(out, raw, den, taken, 0, 1);
  assert.deepEqual([...out], [...raw], 'strength 0: as rendered');
});

test("the Render's batch plan in a project file: this project's setups, recipes once, read back", async () => {
  const { batchPlanOf, setupsOfPlan } = await import('../web/js/batch.js');
  const { batchPlanLine, withoutBatch } = await import('../web/js/templates.js');
  const recipe = (source, u = 0) => ({ source, alongWall: false, hidden: ['tube'], u, colors: { parts: { main: { color: '#ff0000', opacity: 0.5 } }, hang: 'up' } });
  const setups = [
    { id: 1, name: 'front', project: 'Lamp', render: { light: true }, snapshot: { big: true }, saved: 1, recipe: recipe('project "Lamp"\n') },
    { id: 2, name: 'apart', project: 'Lamp', render: { light: false }, snapshot: { big: true }, saved: 2, recipe: recipe('project "Lamp"\n', 1) },
    { id: 3, name: 'other', project: 'Lampshade', render: {}, snapshot: {}, saved: 3, recipe: recipe('project "Lampshade"\n') },
    { id: 4, name: 'old', project: 'Lamp', render: {}, snapshot: {}, saved: 4 },
  ];
  const plan = batchPlanOf(setups, 'Lamp');
  assert.equal(plan.sources.length, 1, 'the recipe once');
  assert.deepEqual(plan.setups.map((s) => s.name), ['front', 'apart'], "this project's, with a recipe");
  assert.ok(!JSON.stringify(plan).includes('big'), 'no beads');
  assert.equal(batchPlanOf(setups, 'Nothing'), null);
  // Through the file's line and back.
  const file = `${batchPlanLine(plan)}\nproject "Lamp"\n`;
  const { text, plan: read } = withoutBatch(file);
  assert.equal(text, 'project "Lamp"\n');
  const back = setupsOfPlan(read, [], 100);
  assert.deepEqual(back.map((s) => [s.id, s.name, s.snapshot, s.recipe.source, s.recipe.u, s.recipe.colors.hang]), [
    [100, 'front', null, 'project "Lamp"\n', 0, 'up'],
    [101, 'apart', null, 'project "Lamp"\n', 1, 'up'],
  ]);
  // Opened again: nothing new.
  assert.equal(setupsOfPlan(read, back, 200).length, 0);
  assert.deepEqual(setupsOfPlan({ sources: [], setups: [{ name: 'x', render: {}, recipe: { source: 3 } }] }, [], 1), [], 'a recipe that is not there');
  assert.deepEqual(setupsOfPlan('nonsense', [], 1), []);
});

test("the Render's batch: setups moved up and down keep their places", async () => {
  const { inBatchOrder, movedInBatch } = await import('../web/js/batch.js');
  const setups = [{ id: 30 }, { id: 10 }, { id: 20 }];
  assert.deepEqual(inBatchOrder(setups).map((s) => s.id), [10, 20, 30], 'as saved');
  const moved = movedInBatch(setups, 30, -1);
  const after = inBatchOrder(setups.map((s) => moved.find((m) => m.id === s.id) || s));
  assert.deepEqual(after.map((s) => s.id), [10, 30, 20]);
  assert.deepEqual(movedInBatch(after, 10, -1), [], 'the first goes no higher');
  assert.deepEqual(movedInBatch(after, 20, 1), [], 'the last no lower');
  // One saved later comes after the moved ones.
  assert.deepEqual(inBatchOrder([...after, { id: 40 }]).map((s) => s.id), [10, 30, 20, 40]);
});

test("the Render's batch pictures as one zip: files in a folder per batch, readable", async () => {
  const { zipFiles, crc32, batchStamp } = await import('../web/js/batch.js');
  const { writeFileSync, mkdtempSync } = await import('node:fs');
  const { execFileSync } = await import('node:child_process');
  const { join } = await import('node:path');
  const { tmpdir } = await import('node:os');
  assert.equal(crc32(new TextEncoder().encode('123456789')), 0xcbf43926);
  assert.equal(batchStamp(new Date(2026, 10, 28, 22, 5)), 'batch-2026-11-28-2205');
  const bytes = (n) => Uint8Array.from({ length: n }, (_, k) => (k * 7) % 256);
  const zip = zipFiles([
    { path: 'batch-2026-11-28-2205/bulb on.png', bytes: bytes(1000) },
    { path: 'batch-2026-11-28-2205/bulb on-denoised.png', bytes: bytes(10) },
  ]);
  const file = join(mkdtempSync(join(tmpdir(), 'zip-')), 'b.zip');
  writeFileSync(file, zip);
  const listed = execFileSync('python3', ['-I', '-c', 'import sys, zipfile; z = zipfile.ZipFile(sys.argv[1]); assert z.testzip() is None; print("|".join(f"{i.filename}:{i.file_size}" for i in z.infolist()))', file], { encoding: 'utf8' }).trim();
  assert.equal(listed, 'batch-2026-11-28-2205/bulb on.png:1000|batch-2026-11-28-2205/bulb on-denoised.png:10');
});

test("a project's own render defaults: the coat hanger turned over against its wall; the owner's changes kept over them", async () => {
  const { renderFor } = await import('../web/js/fixture.js');
  const coat = renderFor('Coat hanger', undefined);
  assert.equal(coat.turn, true);
  assert.equal(coat.light, false);
  assert.deepEqual(coat.wall, { on: true, distance: 0, from: 'back' });
  assert.equal(renderFor('Coat hanger', { turn: false }).turn, false, 'turned back by hand: kept');
  assert.equal(renderFor('Lamp', undefined).turn, false, "others aren't turned");
  assert.equal(renderFor('Lamp', { turn: 'yes' }).turn, false);
});

/**
 * A lamp as in the owner's sketch, hanging: a tube on the socket (r 23) going down 120 mm, a cone
 * out to `rEnd`, a straight end 30 mm long (higher than the kit); the bead `width`.
 */
function standingLamp(rEnd = 80, width = 6) {
  const points = [];
  for (let z = 0; z >= -120; z -= 2.5) points.push([23, z]);
  for (let k = 1; k <= 50; k++) points.push([23 + ((rEnd - 23) * k) / 50, -120 - (130 * k) / 50]);
  for (let z = -252.5; z >= -280; z -= 2.5) points.push([rEnd, z]);
  return new Map([['main', { points, width }]]);
}

test('the cordless kit sits on the lamp\'s bottom, and says what fits there', () => {
  const parts = standingLamp(80);
  const fx = fixtureOf(params({ socket: 'E27' }), parts);
  const kit = wirelessKit(fx, parts, 'bottom');
  // The board: 70 mm across, its underside the floor's allowance up from the end's last point.
  const rs = kit.board.map(([r]) => r);
  assert.equal(Math.max(...rs) - Math.min(...rs), WIRELESS.board);
  assert.ok(Math.abs(Math.min(...kit.board.map(([, z]) => z)) - (-280 + WIRELESS.floor)) < 1e-9);
  // The cell over it, inside the lamp.
  assert.ok(Math.min(...kit.cell.map(([, z]) => z)) > Math.min(...kit.board.map(([, z]) => z)));
  // Inside the walls: 160 less a bead.
  assert.ok(Math.abs(kit.base - 154) < 1e-9);
  assert.equal(kit.fits, true);
  // Too wide for the button (it reaches bases 86 to 96 mm across).
  assert.equal(kit.reaches, false);
  // The socket's cable end faces away, and the tube screwed on it leaves the wires no way past.
  assert.equal(kit.pastSocket, true);
  assert.equal(kit.wiresReach, false);
  // The two wires, one each side of the axis.
  assert.equal(kit.wires.length, 2);
  assert.ok(kit.wires[0].every(([r]) => r > 0) && kit.wires[1].every(([r]) => r < 0));
});

test('a base 92 mm inside takes the button; a base narrower than the board does not take the kit', () => {
  const narrow = standingLamp(49);
  const fx = fixtureOf(params({ socket: 'E27' }), narrow);
  const kit = wirelessKit(fx, narrow, 'bottom');
  assert.ok(Math.abs(kit.base - 92) < 1e-9);
  assert.equal(kit.fits, true);
  assert.equal(kit.reaches, true);
  // At the top, in the tube on the socket (40 mm inside): no room for the board, but the wires go
  // straight to the socket's cable end, well within 300 mm.
  const top = wirelessKit(fx, narrow, 'top');
  assert.equal(top.fits, false);
  assert.equal(top.pastSocket, false);
  assert.ok(top.wireLength < WIRELESS.wires);
  assert.equal(top.wiresReach, true);
});

test('the cordless kit stays at the bottom of the drawing however the lamp hangs', () => {
  const parts = standingLamp(80);
  for (const hang of ['down', 'up']) {
    const fx = fixtureOf(params({ socket: 'E27' }), parts, hang);
    const kit = wirelessKit(fx, parts, 'bottom');
    assert.ok(Math.abs(Math.min(...kit.board.map(([, z]) => z)) - (-280 + WIRELESS.floor)) < 1e-9, hang);
    // The cell above the board, into the lamp.
    assert.ok(Math.min(...kit.cell.map(([, z]) => z)) > Math.min(...kit.board.map(([, z]) => z)));
  }
  assert.equal(wirelessKit(fixtureOf(params({ socket: 'E27' }), parts), new Map(), 'bottom'), null);
});

test('a socket turned round sits where it sat, end for end, and its wires go straight to the base', () => {
  const parts = standingLamp(80);
  const plain = fixtureOf(params({ socket: 'E27' }), parts);
  const turned = fixtureOf(params({ socket: 'E27', socket_turned: true }), parts);
  assert.equal(plain.turned, false);
  assert.equal(turned.turned, true);
  assert.equal(turned.up, -plain.up);
  // The same body, from the other end: the face where the cable end was.
  const span = (fx) => [fx.face, fx.face + fx.up * fx.height].sort((a, b) => a - b);
  assert.deepEqual(span(turned), span(plain));
  // Its cable end towards the base at the bottom: the wires straight down the axis.
  const kit = wirelessKit(turned, parts, 'bottom');
  assert.equal(kit.pastSocket, false);
  assert.equal(kit.room, null);
  assert.equal(kit.wires[0].length, 2);
  assert.ok(kit.wireLength < wirelessKit(plain, parts, 'bottom').wireLength);
  // The outline: the bulb on the other side of the face.
  for (const fx of [plain, turned]) {
    const beyond = fixtureOutline(fx).bulb.map(([, z]) => (z - fx.face) * fx.up);
    assert.ok(Math.max(...beyond) <= 1e-9, 'the bulb on the face side away from the body');
  }
  // Turned, the bulb is where the plain socket's cable end was: the other side of the body.
  const bulbMid = (fx) => fixtureOutline(fx).bulb.reduce((s, [, z]) => s + z, 0) / fixtureOutline(fx).bulb.length;
  assert.ok((bulbMid(turned) - bulbMid(plain)) * plain.up > plain.height);
});

test('the shade on the socket turned round with the hang: the bulb stays as it was, the shade turns', () => {
  // As the Plan's ↓ does on the shade on the socket: its direction and the view's hang together.
  const before = fixtureOf(params({ socket: 'E27' }), shade(23, 20), 'down');
  const after = fixtureOf(params({ socket: 'E27' }), shade(23, 20, -1), 'up');
  // The view is turned the same way, the bulb comes out the same way…
  assert.equal(after.flipped, before.flipped);
  assert.equal(after.up, before.up);
  // …at the start's other end: away from the shade, which now opens over the socket.
  assert.equal(after.shadesBelow, false);
  assert.equal(after.face, 0);
});

test("a recipe's own `bulb_away` decides where the bulb points, whatever the view's hang", () => {
  const parts = shade(23, 20);
  const away = fixtureOf(params({ socket: 'E27', bulb_away: true }), parts, 'down');
  assert.equal(away.shadesBelow, false);
  assert.deepEqual(away, fixtureOf(params({ socket: 'E27' }), parts, 'up'));
  assert.equal(fixtureOf(params({ socket: 'E27', bulb_away: false }), parts, 'up').shadesBelow, true);
});
