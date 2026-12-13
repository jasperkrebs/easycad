// Tests for web/js/print.js (the printers), run with `node --test scripts/` (CI does): the Ginger
// G1's ranges and presets, and the print checks its wiki calls for.

import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import { G1, PRINTERS, applyMaterial, changeSettings, describePrinter, loadProfile, machineGuide, materialOf, newProfile, printChecks, printerFor, profileFrom, settingsOf } from '../web/js/print.js';
import { printerLine, withoutPrinter } from '../web/js/templates.js';

// A stand-in for the browser's localStorage, so settings are saved and reloaded as on a device.
const store = {};
Object.defineProperty(globalThis, 'localStorage', {
  configurable: true,
  value: {
    getItem: (k) => store[k] ?? null,
    setItem: (k, v) => {
      store[k] = String(v);
    },
    removeItem: (k) => {
      delete store[k];
    },
  },
});

beforeEach(() => {
  for (const k of Object.keys(store)) delete store[k];
});

/** Print statistics as the engine reports them: a 100 mm vase spiral by default. */
const stats = (over = {}) => ({
  bounds: { min: [-50, -50, 0], max: [50, 50, 60] },
  printedHeightMm: 60,
  samplesPerTurn: 120,
  travelLengthMm: 0,
  layers: 100,
  maxOverhangDeg: 10,
  flowMm3S: 20,
  widthMm: 2,
  layerMm: 0.6,
  maxFanPct: 0,
  ...over,
});

const find = (checks, pattern) => checks.find(([, text]) => pattern.test(text));

test('recipes name the G1 in old and new words', () => {
  for (const name of ['Ginger G1', 'Klipper pellet', 'ginger', 'G1 pellet']) assert.equal(printerFor(name), 'pellet', name);
  for (const name of ['Bambu P1P 0.4', '', undefined, 'G10 printer']) assert.equal(printerFor(name), 'p1p', String(name));
  assert.equal(PRINTERS.pellet.recipeName, 'Ginger G1');
});

test("the G1's defaults are its bed and its heater limits", () => {
  const p = loadProfile('pellet');
  assert.deepEqual(p.bed, [1000, 1000, 1000]);
  assert.equal(p.maxFlow, 200);
  assert.deepEqual([p.pellet.minExtrudeTemp, p.pellet.maxTemp, p.pellet.maxBed], [160, 280, 110]);
  // EasyGCode's machine settings, so the G-code stays EasyGCode's.
  assert.deepEqual([p.center, p.travelSpeed, p.pellet.up, p.pellet.pa], [[500, 500], 100, 210, 0.3]);
  // The nozzle is chosen per project, not set on the printer.
  assert.equal(p.nozzle, undefined);
});

test("the G1's origin is its bed's centre, and follows the bed", () => {
  assert.deepEqual(loadProfile('pellet').center, [500, 500]);
  const p = loadProfile('pellet');
  const r = changeSettings('pellet', p, { 'bed.0': 800, 'bed.1': 600 });
  assert.deepEqual(r.changed, ['bed.0', 'bed.1']);
  assert.deepEqual(p.center, [400, 300]);
  // Nothing is kept on the device: the project (and its file) keeps them.
  assert.deepEqual(Object.keys(store), []);
  assert.deepEqual(loadProfile('pellet').center, [500, 500]);
  // An origin the user moved stays where they put it, even when the bed changes.
  changeSettings('pellet', p, { 'center.0': 50 });
  changeSettings('pellet', p, { 'bed.0': 1000 });
  assert.deepEqual(p.center, [50, 300]);
  changeSettings('pellet', p, { 'bed.1': 1000 });
  assert.deepEqual(p.center, [50, 500]);
});

test("an origin saved before the G1 followed its bed", () => {
  const key = 'easycad.printer.pellet';
  // EasyGCode's old default was never the user's choice.
  store[key] = JSON.stringify({ center: [125, 125], travelSpeed: 80 });
  let p = loadProfile('pellet');
  assert.deepEqual([p.center, p.travelSpeed], [[500, 500], 80]);
  // With a saved bed of their own, the centre is that bed's.
  store[key] = JSON.stringify({ center: [125, 125], bed: [800, 700, 900] });
  assert.deepEqual(loadProfile('pellet').center, [400, 350]);
  // Any other origin is theirs.
  store[key] = JSON.stringify({ center: [125, 300] });
  assert.deepEqual(loadProfile('pellet').center, [125, 300]);
  store[key] = JSON.stringify({ center: [0, 0], bed: [800, 700, 900] });
  assert.deepEqual(loadProfile('pellet').center, [0, 0]);
  delete store[key];
});

test("the P1P keeps EasyGCode's origin, and a bed change leaves it", () => {
  const p = loadProfile('p1p');
  assert.deepEqual(p.center, [125, 125]);
  changeSettings('p1p', p, { 'bed.0': 300 });
  assert.deepEqual(p.center, [125, 125]);
  store['easycad.printer.p1p'] = JSON.stringify({ center: [125, 125] });
  assert.deepEqual(loadProfile('p1p').center, [125, 125]);
  delete store['easycad.printer.p1p'];
});

test("settings stay inside the G1's own ranges", () => {
  const p = loadProfile('pellet');
  const { changed, notes } = changeSettings('pellet', p, { 'pellet.up': 300, 'pellet.down': 150, 'pellet.bed': 120, travelSpeed: 400 });
  assert.deepEqual(changed, ['pellet.up', 'pellet.down', 'pellet.bed', 'travelSpeed']);
  assert.deepEqual([p.pellet.up, p.pellet.down, p.pellet.bed, p.travelSpeed], [280, 160, 110, 300]);
  assert.equal(notes.length, 4);
  assert.match(notes[0], /clamped to 280 \(range 160\.\.280\)/);
  assert.match(changeSettings('pellet', p, { nozzle: 5 }).notes[0], /not a setting of the Ginger G1/);
  // The P1P keeps the plain ranges.
  const f = loadProfile('p1p');
  changeSettings('p1p', f, { travelSpeed: 400 });
  assert.equal(f.travelSpeed, 400);
  assert.match(changeSettings('p1p', f, { nozzle: 1 }).notes[0], /not a setting of the Bambu P1P/);
});

test("material presets are Ginger Slicer's profiles", () => {
  const p = loadProfile('pellet');
  assert.equal(materialOf('pellet', p), undefined, "EasyGCode's 210 °C isn't one of them");
  const r = applyMaterial('pellet', p, 'colorfabb foam pla');
  assert.deepEqual(r.notes, []);
  assert.deepEqual([p.pellet.up, p.pellet.mid, p.pellet.down, p.pellet.bed, p.maxFlow], [185, 210, 210, 70, 500]);
  assert.equal(materialOf('pellet', p)?.name, 'colorFabb FOAM PLA');
  assert.match(describePrinter('pellet', p), /Material preset: colorFabb FOAM PLA\./);
  changeSettings('pellet', p, { 'pellet.bed': 55 });
  assert.match(describePrinter('pellet', p), /Material preset: none \(own settings\)\./);
  assert.match(applyMaterial('pellet', p, 'Unobtainium').notes[0], /no material preset "Unobtainium" \(one of: Generic PLA, /);
  assert.match(applyMaterial('p1p', loadProfile('p1p'), 'Generic PLA').notes[0], /the Bambu P1P has no material presets/);
  // Every preset is inside the G1's limits.
  for (const m of G1.materials) {
    for (const t of [m.up, m.mid, m.down]) assert.ok(t >= 160 && t <= 280, m.name);
    assert.ok(m.bed <= 110 && m.maxFlow > 0, m.name);
  }
});

test('the G1 checks low flow, pressure advance in vase mode and the fan', () => {
  const p = loadProfile('pellet');
  let checks = printChecks(stats(), 'pellet', p);
  assert.equal(find(checks, /bed/)[0], 'ok');
  assert.deepEqual(find(checks, /this printer manages about 200/)[0], 'ok');
  assert.equal(find(checks, /barrel inlet can plug/)[0], 'warn');
  assert.equal(find(checks, /nozzle/), undefined, 'no nozzle to check a line against');
  assert.equal(find(checks, /pressure advance 0[.,]30/)[0], 'warn');
  assert.equal(find(checks, /Part fan/), undefined);
  // Vase mode is one continuous line, a regular spiral or not (the vessel's spiralize isn't);
  // layers joined by travel moves aren't.
  assert.equal(find(printChecks(stats({ samplesPerTurn: 0 }), 'pellet', p), /pressure advance/)[0], 'warn');
  assert.equal(find(printChecks(stats({ samplesPerTurn: 0, travelLengthMm: 105 }), 'pellet', p), /pressure advance/), undefined);
  assert.equal(find(printChecks(stats({ samplesPerTurn: 0, layers: 1 }), 'pellet', p), /pressure advance/), undefined);

  // A cooler upper zone is what low flow needs; no pressure advance for a spiral.
  changeSettings('pellet', p, { 'pellet.up': 190, 'pellet.pa': 0 });
  checks = printChecks(stats(), 'pellet', p);
  assert.equal(find(checks, /upper zone 20 °C below the others/)[0], 'ok');
  assert.equal(find(checks, /pressure advance/), undefined);
  // Above the low-flow range there's nothing to say about it.
  assert.equal(find(printChecks(stats({ flowMm3S: 180 }), 'pellet', p), /low flow|barrel inlet/i), undefined);

  // Over the max flow: a warning, then a problem.
  assert.equal(find(printChecks(stats({ flowMm3S: 220 }), 'pellet', p), /manages about 200/)[0], 'warn');
  assert.equal(find(printChecks(stats({ flowMm3S: 260 }), 'pellet', p), /manages about 200/)[0], 'bad');
  // A fan event (or the setting) above ~70 %.
  assert.equal(find(printChecks(stats({ maxFanPct: 100 }), 'pellet', p), /Part fan up to 100 %/)[0], 'warn');
  // Off the bed when the origin's too close to its edge (the G1's is its centre: 500 mm from it).
  assert.equal(find(printChecks(stats({ bounds: { min: [-200, -50, 0], max: [200, 50, 60] } }), 'pellet', p), /Off the/), undefined);
  assert.equal(find(printChecks(stats({ bounds: { min: [-200, -50, 0], max: [600, 50, 60] } }), 'pellet', p), /Off the/)[0], 'bad');
});

test('the P1P keeps its own checks', () => {
  const checks = printChecks(stats({ widthMm: 0.45, layerMm: 0.2, flowMm3S: 12 }), 'p1p', loadProfile('p1p'));
  // No line width check: wide lines from a small nozzle print (5 mm from 0.8 mm).
  assert.equal(find(printChecks(stats({ widthMm: 5, layerMm: 0.2, flowMm3S: 12 }), 'p1p', loadProfile('p1p')), /Line width/), undefined);
  assert.equal(find(checks, /manages about 20 mm³\/s$/)[0], 'ok');
  for (const g1 of [/barrel inlet/, /pressure advance/, /Layers/, /Part fan/]) assert.equal(find(checks, g1), undefined, String(g1));
});

test("the agent's guide carries the G1's facts", () => {
  const guide = machineGuide();
  for (const fact of [/1000 × 1000 × 1000 mm/, /mostly runs the 5 mm/, /5 mm: layer 2[.,]5, line 5[.,]5/, /160–280 °C/, /bed up to 110 °C/, /colorFabb FOAM PLA 185\/210\/210, bed 70, 500 mm³\/s/, /stepper too far in past/]) {
    assert.match(guide, fact);
  }
});

test("the bead is EasyGCode's: a rectangle with a half circle each side; blends show their extremes", async () => {
  const { beadArea, beadExtremes } = await import('../web/js/beads.js');
  // 2 × 0.6 mm: 1.4 × 0.6 plus a 0.6 mm circle.
  assert.equal(beadArea(2, 0.6), 1.4 * 0.6 + Math.PI * 0.09);
  // Two beads (and travel, 0): both, smallest first.
  const two = beadExtremes([0, 2, 2, 3, 3, 0], [0, 0.6, 0.6, 0.3, 0.3, 0]);
  assert.equal(two.blended, false);
  assert.deepEqual(
    two.beads.map((b) => [b.w, b.h]),
    [
      [3, 0.3],
      [2, 0.6],
    ],
  );
  // A smooth blend from 2 × 0.6 to 3 × 0.3: only the two ends.
  const n = 50;
  const ws = Array.from({ length: n }, (_, i) => 2 + i / (n - 1));
  const hs = Array.from({ length: n }, (_, i) => 0.6 - (0.3 * i) / (n - 1));
  const blend = beadExtremes(ws, hs);
  assert.equal(blend.blended, true);
  assert.deepEqual(blend.beads.map((b) => [b.w, b.h]).sort(), [
    [2, 0.6],
    [3, 0.3],
  ]);
  // Widths and heights varying apart: the narrowest, widest, flattest and tallest.
  const apart = beadExtremes([2, 2.5, 3, 3.5, 4, 2.2], [0.5, 0.4, 0.6, 0.3, 0.5, 0.7]);
  assert.deepEqual(new Set(apart.beads.map((b) => `${b.w}x${b.h}`)), new Set(['2x0.5', '4x0.5', '3.5x0.3', '2.2x0.7']));
  // A blend whose flattest step is a hair narrower than its widest: one bead, not two.
  const hair = beadExtremes([3, 3.3, 3.6, 3.9, 4.2, 4.49, 4.5], [1.3, 1.4, 1.5, 1.6, 1.8, 2, 2]);
  assert.deepEqual(hair.beads.map((b) => `${b.w}x${b.h}`), ['3x1.3', '4.5x2']);
  assert.deepEqual(beadExtremes([0, 0], [0, 0]).beads, []);
});

test("a project file keeps the printer's settings, and opening it brings them back", () => {
  // The P1P with a hotter nozzle, a slower travel and the fan at half.
  const mine = newProfile('p1p');
  changeSettings('p1p', mine, { 'filament.nozzle': 230, travelSpeed: 60, 'filament.fan': 50 });
  const settings = settingsOf('p1p', mine);
  assert.equal(settings['filament.nozzle'], 230);
  assert.ok(!('pellet.up' in settings), "the P1P's settings only");
  // Written as a line of the file, and read back out of it (the recipe left as it was).
  const file = `${printerLine('p1p', settings)}\n\nproject "Test"\n`;
  const { text, printer } = withoutPrinter(file);
  assert.equal(text, 'project "Test"\n');
  assert.equal(printer?.printer, 'p1p');
  assert.deepEqual(profileFrom('p1p', printer?.settings ?? {}), mine);
  // Only the file keeps them: nothing went to the device, and a new project starts from the
  // printer's defaults.
  assert.deepEqual(Object.keys(store), []);
  assert.equal(newProfile('p1p').filament.nozzle, PRINTERS.p1p.defaults.filament.nozzle);
});

test("a file's printer settings are checked as the Print tab checks them", () => {
  const p = profileFrom('pellet', { 'pellet.up': 999, travelSpeed: 'fast', 'filament.nozzle': 230, unknown: 1, includeStartEnd: false });
  assert.equal(p.pellet.up, G1.limits.maxTemp, 'kept inside the heater limit');
  assert.equal(p.travelSpeed, loadProfile('pellet').travelSpeed, 'not a number: the default');
  assert.equal(p.filament.nozzle, PRINTERS.pellet.defaults.filament.nozzle, "not the G1's setting");
  assert.equal(p.includeStartEnd, false);
  // A line that isn't readable, or isn't settings, gives none (and still goes).
  assert.deepEqual(withoutPrinter('#~ printer {oops\nx'), { text: 'x', printer: null });
  assert.deepEqual(withoutPrinter('#~ printer {"printer":"p1p"}\nx'), { text: 'x', printer: null });
});

test('the scale: typed as 1:N, N or a factor; the estimate scaled with it', async () => {
  const { parseScale, scaleRatio, scaledStats } = await import('../web/js/print.js');
  assert.equal(parseScale('10'), 0.1);
  assert.equal(parseScale('1:10'), 0.1);
  assert.equal(parseScale('1 / 4'), 0.25);
  assert.equal(parseScale('2:1'), 2);
  assert.equal(parseScale('0,5'), 0.5);
  assert.equal(parseScale('1'), 1);
  for (const bad of ['', 'x', '0', '1:1000', '-2']) assert.equal(parseScale(bad), null, bad);
  assert.equal(scaleRatio(0.1), '1:10');
  assert.equal(scaleRatio(1 / 3), '1:3');
  assert.equal(scaleRatio(2), '2:1');
  const st = { layers: 10, printedHeightMm: 20, pathLengthMm: 3000, travelLengthMm: 0, beadAreaMm2: 9.14, volumeMm3: 28000, massGPla: 35, timeS: 280, flowMm3S: 100, byFlow: true, speedMmS: 10.9, widthMm: 5, layerMm: 2, bounds: { min: [-50, -50, 0], max: [50, 50, 20] } };
  const s = scaledStats(st, 0.1, { maxFlow: 20, travelSpeed: 100 });
  assert.equal(s.layers, 10);
  assert.ok(Math.abs(s.printedHeightMm - 2) < 1e-9);
  assert.ok(Math.abs(s.widthMm - 0.5) < 1e-9 && Math.abs(s.layerMm - 0.2) < 1e-9);
  assert.ok(Math.abs(s.massGPla - 0.035) < 1e-9);
  assert.deepEqual(s.bounds.max.map((v) => Math.round(v * 10) / 10), [5, 5, 2]);
  // 20 mm³/s through a 0.09 mm² bead is over 200 mm/s: the nozzle at the travel speed.
  assert.equal(s.speedMmS, 100);
  assert.ok(s.flowMm3S <= 20);
  assert.equal(scaledStats(st, 1, {}), st);
});
