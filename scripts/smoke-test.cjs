// Smoke test for the web app: serves web/, opens it in headless Chromium at phone and desktop
// sizes, waits for the Rust engine, then opens a settings fold-out and changes a setting, edits
// and breaks the recipe, switches templates, opens a project file, reloads, and saves files: an
// STL, the lampshade's STEP solid, and the spiral disc's G-code, which must match the
// G-code EasyGCode itself writes (fixtures/easygcode/). Checks that nothing errored.
//
//   node scripts/smoke-test.cjs [screenshot-dir]
//
// Needs Playwright (`npm i -g playwright`, or NODE_PATH pointing at a global install) and a
// built engine (scripts/build-web.sh). Exits non-zero on any failure.

const { chromium } = require('playwright');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { waitForServer } = require('./test-helpers.cjs');

const root = path.join(__dirname, '..', 'web');
const port = 8000 + Math.floor(Math.random() * 1000);
const shots = process.argv[2];

/** The gallery's templates in order: each one, then its variants. */
const gallery = (() => {
  const { templates } = JSON.parse(fs.readFileSync(path.join(root, 'templates/index.json'), 'utf8'));
  const variantOf = (t) => (templates.some((p) => p.id === t.parent) ? t.parent : null);
  return templates.filter((t) => !variantOf(t)).flatMap((t) => [t, ...templates.filter((v) => variantOf(v) === t.id)]).map((t) => t.id);
})();

/** G-code commands without comments or blank lines. */
const commands = (text) =>
  text
    .split('\n')
    .map((l) => l.replace(/;.*/, '').trim())
    .filter(Boolean);

/** The same command, with numbers equal to the last printed digit (as the Rust golden test). */
function sameCommand(a, b) {
  if (a === b) return true;
  const ta = a.split(' ');
  const tb = b.split(' ');
  return (
    ta.length === tb.length &&
    ta.every((x, i) => {
      const y = tb[i];
      if (x === y) return true;
      if (x[0] !== y[0] || !'XYZE'.includes(x[0])) return false;
      return Math.abs(Number(x.slice(1)) - Number(y.slice(1))) <= (x[0] === 'E' ? 1.01e-5 : 1.01e-3);
    })
  );
}

/** Opens a template from the Templates page (web/js/gallery.js). */
async function pickTemplate(page, id) {
  await page.click('#templatesButton');
  await page.click(`#galleryGrid .tile[data-id="${id}"]`);
}

/** Opens every settings group (fold-out), so their settings can be typed into. */
async function openGroups(page) {
  await page.evaluate(() => document.querySelectorAll('#settings details.group').forEach((d) => (d.open = true)));
}

/** Clicks a button that saves a file, and returns the file's name and bytes. */
async function saveFrom(page, selector) {
  const [download] = await Promise.all([page.waitForEvent('download', { timeout: 30000 }), page.click(selector)]);
  return { name: download.suggestedFilename(), data: fs.readFileSync(await download.path()) };
}

(async () => {
  const server = spawn('python3', ['-m', 'http.server', String(port), '--bind', '127.0.0.1'], { cwd: root, stdio: 'ignore' });
  const failures = [];
  let browser;
  try {
    const url = `http://127.0.0.1:${port}/index.html`;
    await waitForServer(url);
    browser = await chromium.launch();
    for (const [name, opts] of [
      ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 2 }],
      ['desktop', { viewport: { width: 1366, height: 860 } }],
    ]) {
      const ctx = await browser.newContext(opts);
      const page = await ctx.newPage();
      page.on('pageerror', (e) => failures.push(`${name}: page error: ${e.message}`));
      page.on('console', (m) => {
        if (m.type() === 'error') failures.push(`${name}: console error: ${m.text()}`);
      });
      await page.goto(url);
      const status = () => page.textContent('#status');
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });

      // The commands for agents (window.easycad, docs/agents.md): there, ready, and answering
      // without changing anything.
      if (name === 'desktop') {
        const api = await page.evaluate(async () => {
          const e = /** @type {any} */ (window).easycad;
          const saved = await e.save();
          const bad = await e.set({ no_such_setting: 1 });
          return { ready: e.status().ready, settings: e.settings().length, saved: /^easycad 0\.1/m.test(saved), bad: bad.ok, files: e.files().length, look: (await e.look('shape')).startsWith('data:image/jpeg') };
        });
        if (!api.ready || !api.settings || !api.saved || api.bad !== false || !api.files || !api.look) failures.push(`${name}: window.easycad: ${JSON.stringify(api)}`);
      }

      // The lampshade opens first. Its settings are fold-outs, one per group: the first open,
      // the others closed until tapped (and remembered).
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Lampshade', null, { timeout: 15000 });
      // The groups that show for the cone it opens with (a shape's own group, like "Own shade",
      // shows only for that shape, so the template can add such groups freely).
      const groupNames = await page.evaluate(() =>
        [...document.querySelectorAll('#settings details.group')].filter((d) => d.offsetParent !== null).map((d) => d.querySelector('summary .group-name')?.textContent ?? ''),
      );
      if (groupNames.join() !== 'Socket,Shade,Pattern,Print,Overhangs,Brim') failures.push(`${name}: settings groups: ${groupNames.join()}`);
      const openNow = await page.locator('#settings details.group[open] .group-name').allTextContents();
      if (openNow.join() !== 'Socket') failures.push(`${name}: open at first: ${openNow.join()}`);
      if (await page.isVisible('#set-opening')) failures.push(`${name}: a closed group's setting is visible`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-foldouts.png`), fullPage: name === 'phone' });
      // Settings that don't apply to the chosen shape are hidden: the own shade's points, the
      // sphere's size, the brim's lines while the brim is off.
      if (await page.locator('#settings details.group:has(#set-own_r)').isVisible()) failures.push(`${name}: the own shade's group shows for a cone`);
      if (await page.isVisible('#set-brim_lines')) failures.push(`${name}: the brim's lines show with the brim off`);
      await page.click('#settings details.group:has(#set-opening) > summary');
      await page.selectOption('#set-shape', 'own');
      await page.waitForFunction(() => /^param shape\s+= "own"/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
      await page.click('#settings details.group:has(#set-own_r) > summary');
      if (!(await page.isVisible('#set-own_r'))) failures.push(`${name}: the own shade's points don't show for "own"`);
      if (await page.isVisible('#set-sphere')) failures.push(`${name}: the sphere's size shows for "own"`);
      await page.selectOption('#set-shape', 'cone');
      await page.waitForFunction(() => /^param shape\s+= "cone"/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
      if (!(await page.isVisible('#set-opening'))) failures.push(`${name}: tapping the Shade group didn't open it`);

      // A slider value is written into the recipe text.
      const hudBefore = await page.textContent('#hud');
      await page.fill('#set-opening', '120');
      await page.dispatchEvent('#set-opening', 'change');
      await page.waitForFunction((before) => document.getElementById('hud').textContent !== before, hudBefore, { timeout: 15000 });
      await page.click('#tab-recipe');
      await page.waitForFunction(() => /param opening\s+= 120 mm/.test(document.getElementById('recipe').value), null, { timeout: 15000 });
      const steps = await page.locator('#steps li').count();
      if (steps < 10) failures.push(`${name}: expected the lampshade's steps, got ${steps}`);

      // Editing the recipe and pressing Run rebuilds the settings window (the Shade group stays open).
      const edited = (await page.inputValue('#recipe')).replace(/param opening(\s+)= 120 mm/, 'param opening$1= 130 mm');
      await page.fill('#recipe', edited);
      await page.click('#runRecipe');
      await page.waitForFunction(() => document.getElementById('set-opening')?.value === '130', null, { timeout: 15000 });
      if (!(await page.locator('#settings details.group:has(#set-opening)').getAttribute('open') !== null)) failures.push(`${name}: the Shade group closed after a run`);

      // A broken recipe shows its problem by line, without crashing anything.
      await page.fill('#recipe', 'x = (1 +\n');
      await page.click('#runRecipe');
      await page.waitForFunction(() => document.querySelectorAll('#problems li').length === 1, null, { timeout: 15000 });
      if (!/problem/.test(await status())) failures.push(`${name}: status should report the recipe problem, got "${await status()}"`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-recipe-error.png`), fullPage: name === 'phone' });

      // Templates replace the project. The gallery offers the shipped list (it changes from the
      // app, docs/templates.md), each variant after its template.
      await page.click('#tab-settings');
      await page.click('#templatesButton');
      const offered = await page.locator('#galleryGrid .tile').evaluateAll((ts) => ts.map((t) => t.dataset.id));
      await page.click('#galleryClose');
      if (offered.join() !== gallery.join()) failures.push(`${name}: templates offered: ${offered.join()}, not ${gallery.join()}`);
      if (await page.isVisible('#tab-graph')) failures.push(`${name}: the Graph tab is still there`);
      await pickTemplate(page, 'vessel');
      // The project was edited, so the page asks before replacing it.
      if (!(await page.isVisible('#replaceConfirm'))) failures.push(`${name}: no confirmation before replacing an edited project`);
      await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Vessel', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-settings.png`), fullPage: name === 'phone' });

      // A phone: the panels reach the bottom of the screen, and the grip under the view sizes
      // it (small: one row of buttons; a double tap back to the usual size).
      if (name === 'phone') {
        const sizes = () => page.evaluate(() => ({ stage: document.querySelector('.view-stage').getBoundingClientRect().height, bottom: document.querySelector('.side').getBoundingClientRect().bottom, screen: innerHeight, compact: document.body.classList.contains('view-compact') }));
        const before = await sizes();
        if (Math.abs(before.bottom - before.screen) > 1) failures.push(`${name}: the panels end at ${before.bottom}, the screen at ${before.screen}`);
        const g = await page.locator('#viewGrip').boundingBox();
        await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
        await page.mouse.down();
        await page.mouse.move(g.x + g.width / 2, g.y - 200, { steps: 6 });
        await page.mouse.up();
        const small = await sizes();
        if (!(small.stage < before.stage - 100) || !small.compact) failures.push(`${name}: the grip didn't make the view small: ${JSON.stringify(small)}`);
        await page.dblclick('#viewGrip');
        const back = await sizes();
        if (Math.abs(back.stage - before.stage) > 2 || back.compact) failures.push(`${name}: a double tap didn't bring the view back: ${JSON.stringify(back)}`);
      }

      // The Champagne glass opens with its inside drawn in section (glass.js).
      await pickTemplate(page, 'champagne-glass');
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Champagne glass', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
      if (!(await page.locator('#settings .petal-editor canvas').count())) failures.push(`${name}: the glass has no editor for its inside`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-glass.png`), fullPage: name === 'phone' });

      // The Fruit bowl opens with its profile drawn (fruit-bowl.js, the shared profile editor).
      await pickTemplate(page, 'fruit-bowl');
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Fruit bowl', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
      if (!(await page.locator('#settings .petal-editor canvas').count())) failures.push(`${name}: the Fruit bowl has no editor for its profile`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-fruit-bowl.png`), fullPage: name === 'phone' });

      // The Vessel's profile drawn as a curve (vessel.js, the same editor).
      await pickTemplate(page, 'vessel');
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Vessel', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
      await openGroups(page);
      await page.selectOption('#set-profile_kind', 'curve');
      await page.waitForFunction(() => document.querySelectorAll('#settings .petal-editor canvas').length > 0, null, { timeout: 15000 }).catch(() => failures.push(`${name}: the Vessel's curve has no editor`));

      // A project file opens (a test recipe that isn't a template), and its shape saves as a
      // closed STL mesh.
      const vaseFile = fs.readFileSync(path.join(__dirname, '..', 'fixtures', 'recipes', 'twisted-vase.easycad'));
      await page.setInputFiles('#projectFile', { name: 'twisted-vase.easycad', mimeType: 'text/plain', buffer: vaseFile });
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Twisted star vase', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      const stl = await saveFrom(page, '#exportButtons button:text("twisted-vase.stl")');
      const triangles = stl.data.readUInt32LE(80);
      if (stl.name !== 'twisted-vase.stl' || stl.data.length !== 84 + 50 * triangles || triangles < 1000) {
        failures.push(`${name}: bad STL ${stl.name}: ${stl.data.length} bytes, ${triangles} triangles`);
      }

      // Set views and parallel / perspective: parallel by default, the choice remembered.
      if ((await page.getAttribute('#viewParallel', 'aria-pressed')) !== 'true') failures.push(`${name}: the view isn't parallel by default`);
      for (const v of ['front', 'side', 'top', 'iso']) {
        await page.click(`button[data-view="${v}"]`);
        if (shots && v !== 'iso') await page.screenshot({ path: path.join(shots, `smoke-${name}-view-${v}.png`) });
      }
      await page.click('#viewParallel');
      if ((await page.getAttribute('#viewParallel', 'aria-pressed')) !== 'false') failures.push(`${name}: the view didn't switch to perspective`);
      await page.click('button[data-view="front"]');
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-view-front-perspective.png`) });
      await page.click('#viewParallel');
      await page.click('button[data-view="iso"]');

      await page.click('button[data-mode="path"]');
      await page.click('#tab-print');
      const stats = await page.locator('#stats .stat').count();
      if (stats !== 6) failures.push(`${name}: expected 6 print stats, got ${stats}`);
      if ((await page.inputValue('#printer')) !== 'p1p') failures.push(`${name}: the vase should pick the P1P`);
      // On the P1P, the G-code packaged for Bambu Connect: a stored zip holding the same G-code.
      await page.click('#tab-settings');
      const plain = await saveFrom(page, '#exportButtons button.primary');
      const bambu = await saveFrom(page, '#exportButtons button:text-matches("Bambu Connect")');
      const inner = (() => {
        const z = bambu.data;
        for (let at = 0; z.readUInt32LE(at) === 0x04034b50; ) {
          const [size, len, extra] = [z.readUInt32LE(at + 18), z.readUInt16LE(at + 26), z.readUInt16LE(at + 28)];
          const fileName = z.subarray(at + 30, at + 30 + len).toString();
          const data = z.subarray(at + 30 + len + extra, at + 30 + len + extra + size);
          if (fileName === 'Metadata/plate_1.gcode') return data;
          at += 30 + len + extra + size;
        }
        return null;
      })();
      if (!bambu.name.endsWith('.gcode.3mf') || !inner || !inner.equals(plain.data)) failures.push(`${name}: the Bambu file ${bambu.name} doesn't hold the G-code`);
      await page.click('#tab-print');

      // The project survives a reload (remembered on the device).
      await page.reload();
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Twisted star vase', null, { timeout: 30000 });

      // EasyGCode's spiral disc, rebuilt as a recipe from general steps, prints EasyGCode's G-code.
      await page.click('#tab-settings');
      await pickTemplate(page, 'spiral-disc');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Spiral disc', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-disc-settings.png`), fullPage: name === 'phone' });
      const printerFields = async (values) => {
        await page.click('#tab-print');
        if (!(await page.isVisible('#printerSettings input'))) await page.click('#panel-print summary');
        for (const [key, v] of Object.entries(values)) {
          await page.fill(`#printer-${key}`, String(v));
          await page.dispatchEvent(`#printer-${key}`, 'change');
        }
      };
      // The G1's origin is its bed's centre (500/500); EasyGCode's fixtures were written with
      // the origin at its own 125/125.
      const EASYGCODE_ORIGIN = { 'center-0': 125, 'center-1': 125 };
      if ((await page.inputValue('#printer')) !== 'pellet') failures.push(`${name}: the spiral disc should pick the G1`);
      await printerFields({});
      const origin = [await page.inputValue('#printer-center-0'), await page.inputValue('#printer-center-1')].join('/');
      if (origin !== '500/500') failures.push(`${name}: the G1's origin should be its bed's centre, got ${origin}`);
      await printerFields(EASYGCODE_ORIGIN);
      await page.click('#tab-settings');
      const gcode = await saveFrom(page, '#exportButtons button.primary');
      const want = commands(fs.readFileSync(path.join(__dirname, '..', 'fixtures', 'easygcode', 'sdisc-flow.gcode'), 'utf8'));
      const got = commands(gcode.data.toString('utf8'));
      const differ = got.findIndex((c, i) => !sameCommand(c, want[i] ?? ''));
      if (gcode.name !== 'spiral-disc.gcode' || got.length !== want.length || differ >= 0) {
        failures.push(
          `${name}: spiral disc G-code ${gcode.name} differs from EasyGCode's: ${got.length} vs ${want.length} commands, first difference at ${differ}: "${got[differ]}" vs "${want[differ]}"`,
        );
      }
      // The same print saved scaled 1:10 (a test print): the button says so, the G-code too.
      await page.fill('#exportScale', '1:10');
      await page.press('#exportScale', 'Enter');
      if (!/· 1:10/.test(await page.textContent('#exportButtons button.primary'))) failures.push(`${name}: the G-code button doesn't show the scale`);
      const scaledFile = await saveFrom(page, '#exportButtons button.primary').catch(async (e) => { throw new Error(`${e.message}; note: ${await page.textContent('#exportNote')}`); });
      if (scaledFile.name !== 'spiral-disc-1to10.gcode' || !scaledFile.data.toString('utf8').includes('; scaled 1:10 (positions, line widths and layer heights)')) {
        failures.push(`${name}: the scaled G-code (${scaledFile.name}) isn't scaled`);
      }
      await page.fill('#exportScale', '1');
      await page.press('#exportScale', 'Enter');
      if ((await page.inputValue('#exportScale')) !== '1:1' || /·/.test(await page.textContent('#exportButtons button.primary'))) failures.push(`${name}: the scale didn't go back to 1:1`);
      // So do the thread connector and the lampshade (EasyGCode's defaults, its pellet printer),
      // and the bend stool: the owner's own, with their G1's settings (the stool centred at
      // 500/500, zones at 195 °C, the bed at 65 °C, travel at 50 mm/s).
      for (const [id, title, fixture] of [
        ['thread-connector', 'Thread connector', 'thread-default.gcode'],
        ['bend-stool', 'Bend stool', 'stool-legs.gcode'],
        ['lampshade', 'Lampshade', 'lampshade-flow.gcode'],
      ]) {
        await page.click('#tab-settings');
        await pickTemplate(page, id);
        // A setting changed for the one before (the stool's brim), so the page asks first.
        if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
        await page.waitForFunction((t) => document.getElementById('projectName').textContent === t, title, { timeout: 15000 });
        await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
        if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-${id}.png`), fullPage: name === 'phone' });
        // A new project starts from the printer's defaults (the settings belong to the project,
        // not the device): the origin moved for the one before is back at the bed's centre.
        if (id !== 'bend-stool') {
          await printerFields({});
          const fresh = [await page.inputValue('#printer-center-0'), await page.inputValue('#printer-center-1')].join('/');
          if (fresh !== '500/500') failures.push(`${name}: ${id} didn't start from the G1's defaults: origin ${fresh}`);
          await printerFields(EASYGCODE_ORIGIN);
          await page.click('#tab-settings');
        }
        // The lampshade's steady start (for pellet extruders) is EasyCAD's own: off, it's
        // EasyGCode's ramp.
        if (id === 'lampshade') {
          await openGroups(page);
          await page.uncheck('#set-steady');
          await page.waitForFunction(() => /^param steady\s+= false/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
          // EasyGCode closes with a flat turn; the template ends on an open spiral.
          await page.check('#set-flat_top');
          await page.waitForFunction(() => /^param flat_top\s+= true/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
          await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
          // EasyGCode widens the beads on overhangs; the template squeezes the layers.
          await page.selectOption('#set-compensation', 'width');
          await page.waitForFunction(() => /^param compensation = "width"/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
          await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
          // At full strength, even at every angle (the template's is test 8's steep curve).
          for (const [setting, value, line] of [
            ['steep', '0', /^param steep\s+= 0 /m],
            ['strength', '100', /^param strength\s+= 100 %/m],
          ]) {
            await page.fill(`#set-${setting}`, value);
            await page.dispatchEvent(`#set-${setting}`, 'change');
            await page.waitForFunction((src) => new RegExp(src, 'm').test(document.getElementById('recipe').value), line.source, { timeout: 15000 });
          }
          await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
        }
        if (id === 'bend-stool') {
          // The fixture brims the bottom layer's outline (three lines).
          await openGroups(page);
          await page.uncheck('#set-brim_top');
          await page.waitForFunction(() => /^param brim_top\s+= false/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
          await printerFields({ 'center-0': 500, 'center-1': 500, travelSpeed: 50, 'pellet-up': 195, 'pellet-mid': 195, 'pellet-down': 195, 'pellet-bed': 65 });
          await page.click('#tab-settings');
        }
        const file = await saveFrom(page, '#exportButtons button.primary');
        if (id === 'bend-stool') {
          await page.click('#tab-print');
          await page.click('#printerSettings button:text("Back to the defaults")');
          // The defaults put the origin back at the bed's centre; the lampshade's fixture
          // is EasyGCode's.
          await printerFields(EASYGCODE_ORIGIN);
          await page.click('#tab-settings');
        }
        const expected = commands(fs.readFileSync(path.join(__dirname, '..', 'fixtures', 'easygcode', fixture), 'utf8'));
        const ours = commands(file.data.toString('utf8'));
        const at = ours.findIndex((c, i) => !sameCommand(c, expected[i] ?? ''));
        if (file.name !== `${id}.gcode` || ours.length !== expected.length || at >= 0) {
          failures.push(
            `${name}: ${id} G-code ${file.name} differs from EasyGCode's: ${ours.length} vs ${expected.length} commands, first difference at ${at}: "${ours[at]}" vs "${expected[at]}"`,
          );
        }
        // The lampshade's wall also saves as a STEP solid, for a manufacturer who slices it.
        if (id === 'lampshade') {
          const step = await saveFrom(page, '#exportButtons button:text("lampshade.step")');
          const text = step.data.toString('utf8');
          if (step.name !== 'lampshade.step' || !text.startsWith('ISO-10303-21;') || !/SHELL_BASED_SURFACE_MODEL/.test(text) || !/CONICAL_SURFACE/.test(text)) {
            failures.push(`${name}: lampshade STEP ${step.name} (${step.data.length} bytes) isn't a solid: ${text.slice(0, 60)}`);
          }
        }
      }

      // The vessel is built from general steps, not checked line by line against EasyGCode:
      // the app must still make its G-code (one line from the bottom's centre to the rim).
      await page.click('#tab-settings');
      await pickTemplate(page, 'vessel');
      // The lampshade's setting was changed, so the app asks before replacing it.
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Vessel', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-vessel.png`), fullPage: name === 'phone' });
      const vessel = (await saveFrom(page, '#exportButtons button.primary')).data.toString('utf8');
      const travels = commands(vessel).filter((c) => c.startsWith('G0 X')).length;
      if (!/^; EasyCAD — Vessel/.test(vessel) || travels !== 1) failures.push(`${name}: vessel G-code: ${travels} travels`);

      await page.click('#tab-print');
      if ((await page.inputValue('#printer')) !== 'pellet') failures.push(`${name}: the disc should pick the pellet printer`);
      if (!(await page.isVisible('#printerSettings input'))) await page.click('#panel-print summary');
      const fields = await page.locator('#printerSettings .setting').count();
      if (fields < 10) failures.push(`${name}: expected the printer settings, got ${fields} fields`);
      // The pellet printer is the Ginger G1: its bed, and checks from its wiki. The
      // vessel's 20 mm³/s is in the G1's low-flow range, so the upper zone should run cooler;
      // colorFabb FOAM PLA's profile does that.
      const checksText = () => page.textContent('#checks');
      if (!/On the 1[.,]?000 × 1[.,]?000 mm bed/.test(await checksText())) failures.push(`${name}: the G1's bed isn't checked: ${await checksText()}`);
      if (!/barrel inlet can plug/.test(await checksText())) failures.push(`${name}: no low-flow warning for the G1: ${await checksText()}`);
      if (!/vase-mode spiral with pressure advance 0[.,]3/.test(await checksText())) failures.push(`${name}: no pressure-advance note for the vessel's spiral`);
      await page.selectOption('#printer-material', 'colorFabb FOAM PLA');
      const zones = await Promise.all(['up', 'mid', 'down', 'bed'].map((k) => page.inputValue(`#printer-pellet-${k}`)));
      if (zones.join('/') !== '185/210/210/70') failures.push(`${name}: the FOAM PLA preset set ${zones.join('/')}`);
      await page
        .waitForFunction(() => /upper zone 25 °C below the others/.test(document.getElementById('checks').textContent), null, { timeout: 15000 })
        .catch(() => failures.push(`${name}: the low-flow check didn't see the cooler upper zone`));
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-disc-print.png`), fullPage: name === 'phone' });
      await page.click('#printerSettings button:text("Back to the defaults")');
      if ((await page.inputValue('#printer-pellet-up')) !== '210') failures.push(`${name}: back to the defaults didn't reset the zones`);
      // Choosing a printer names it in the recipe, so the project opens with it next time.
      await page.selectOption('#printer', 'p1p');
      await page
        .waitForFunction(() => /^printer "Bambu P1P 0\.4"$/m.test(document.getElementById('recipe').value), null, { timeout: 15000 })
        .catch(() => failures.push(`${name}: choosing the P1P didn't rewrite the recipe's printer line`));
      if (!/G-code for the Bambu P1P/.test(await page.textContent('#exportButtons'))) failures.push(`${name}: the G-code button didn't follow the printer`);

      // The salt & pepper shaker: two parts (a container and its lid) from one set of settings,
      // each its own G-code file; its body follows a list setting, edited as a table.
      await page.click('#tab-settings');
      await pickTemplate(page, 'salt-shaker');
      // Choosing the P1P edited the vessel's printer line, so the page asks first.
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Salt & pepper shaker', null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      await openGroups(page);
      const parts = await page.locator('#exportButtons button.primary').allTextContents();
      if (parts.length !== 2 || !/Ginger G1: base$/.test(parts[0]) || !/Ginger G1: lid$/.test(parts[1])) failures.push(`${name}: shaker G-code buttons: ${parts.join(' | ')}`);
      const lidFile = await saveFrom(page, '#exportButtons button.primary >> nth=1');
      if (lidFile.name !== 'salt-pepper-shaker-lid.gcode' || !/^; EasyCAD — Salt & pepper shaker — lid\n/.test(lidFile.data.toString('utf8'))) {
        failures.push(`${name}: the lid's G-code is ${lidFile.name}: ${lidFile.data.toString('utf8').slice(0, 60)}`);
      }
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker.png`), fullPage: name === 'phone' });
      // Its parts show and hide like layers: a toggle per part in the 3D view.
      const toggles = page.locator('#viewParts button');
      if ((await toggles.allTextContents()).join() !== 'base,lid') failures.push(`${name}: part toggles: ${(await toggles.allTextContents()).join()}`);
      await toggles.nth(1).click();
      if ((await toggles.nth(1).getAttribute('aria-pressed')) !== 'false') failures.push(`${name}: the lid's toggle didn't hide it`);
      await toggles.nth(1).click();
      if ((await toggles.nth(1).getAttribute('aria-pressed')) !== 'true') failures.push(`${name}: the lid's toggle didn't show it again`);
      // A decimal comma, as an iPhone in a comma language types it, is taken; and a field that can
      // go negative has a ± button (the phone's decimal keypad has no minus key).
      await page.fill('#set-line', '2,5');
      await page.dispatchEvent('#set-line', 'change');
      await page
        .waitForFunction(() => /^param line\s+= 2\.5 mm/m.test(document.getElementById('recipe').value) && document.getElementById('set-line').value === '2.5', null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: "2,5" wasn't taken as 2.5: ${(await page.inputValue('#recipe')).match(/^param line.*$/m)}`));
      await page.fill('#set-line', '2');
      await page.dispatchEvent('#set-line', 'change');
      if ((await page.getAttribute('#set-line', 'inputmode')) !== 'decimal') failures.push(`${name}: number fields should ask for the decimal keypad`);
      await page.fill('#set-fit', '0,2');
      await page.dispatchEvent('#set-fit', 'change');
      await page.click('#set-fit >> xpath=preceding-sibling::button[contains(@class, "sign")]');
      await page
        .waitForFunction(() => document.getElementById('set-fit').value === '-0.2', null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: ± didn't flip the fit: ${await page.inputValue('#set-fit')}`));
      await page.fill('#set-fit', '0');
      await page.dispatchEvent('#set-fit', 'change');
      // A row added to the list setting, given a radius, then removed: the recipe follows.
      const body = (src) => (src.match(/^param body\s+= (\[.*\])/m) || [])[1];
      const rows = () => page.locator('.setting.list .list-row').count();
      await page.click('.setting.list .list-add button');
      if ((await rows()) !== 4) failures.push(`${name}: adding a row gave ${await rows()} rows`);
      await page.fill('#set-body-3-1', '30');
      await page.dispatchEvent('#set-body-3-1', 'change');
      await page
        .waitForFunction(() => /^param body\s+= \[\[0, 33\], \[0\.45, 38\], \[1, 32\], \[1, 30\]\]/m.test(document.getElementById('recipe').value), null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: the new row didn't reach the recipe: ${body(await page.inputValue('#recipe'))}`));
      // A row put in between the first two: halfway, value by value; then removed again.
      await page.click('.setting.list .list-row >> nth=0 >> button[title="Add a row below this one"]');
      await page
        .waitForFunction(() => /^param body\s+= \[\[0, 33\], \[0\.225, 35\.5\], \[0\.45, 38\]/m.test(document.getElementById('recipe').value), null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: a row put in between didn't reach the recipe: ${body(await page.inputValue('#recipe'))}`));
      await page.click('.setting.list .list-row >> nth=1 >> button[title="Remove this row"]');
      await page.click('.setting.list .list-row >> nth=3 >> button[title="Remove this row"]');
      await page
        .waitForFunction(() => /^param body\s+= \[\[0, 33\], \[0\.45, 38\], \[1, 32\]\] /m.test(document.getElementById('recipe').value), null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: removing the row didn't reach the recipe: ${body(await page.inputValue('#recipe'))}`));
      // The spiral discs' own bead (0: the walls'): typed in, written into the recipe, run.
      const hudDisc = await page.textContent('#hud');
      for (const [id, v] of [['disc_layer', '0.3'], ['disc_line', '3'], ['fade_in', '12'], ['fade_out', '12']]) {
        await page.fill(`#set-${id}`, v);
        await page.dispatchEvent(`#set-${id}`, 'change');
      }
      await page
        .waitForFunction(() => /^param disc_layer\s+= 0\.3 mm/m.test(document.getElementById('recipe').value) && /^param disc_line\s+= 3 mm/m.test(document.getElementById('recipe').value), null, { timeout: 15000 })
        .catch(async () => failures.push(`${name}: the disc's bead didn't reach the recipe`));
      await page
        .waitForFunction((before) => document.getElementById('hud').textContent !== before, hudDisc, { timeout: 15000 })
        .catch(() => failures.push(`${name}: the disc's bead didn't change the print`));
      const discProblems = await page.locator('#problems li').count();
      if (discProblems) failures.push(`${name}: ${discProblems} problem(s) with the disc's own bead`);
      // With the settings scrolled down that far, the page itself hasn't moved: only the panels
      // scroll, and the 3D view is still in sight.
      if (await page.evaluate(() => document.scrollingElement.scrollHeight > window.innerHeight + 1)) failures.push(`${name}: the page scrolls; only the panels should`);
      const sideScrolled = await page.evaluate(() => /** @type {HTMLElement} */ (document.querySelector('.side')).scrollTop);
      const view = await page.locator('.viewport').boundingBox();
      const tall = page.viewportSize()?.height ?? 0;
      if (!(sideScrolled > 0) || !view || view.y < 0 || view.y + view.height > tall + 1) failures.push(`${name}: panels scrolled ${sideScrolled}, the 3D view at ${JSON.stringify(view)}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-disc.png`), fullPage: name === 'phone' });
      // The toolpath as solid beads at their real width and height, as slicers draw them; seen
      // from the front, the spiral discs' 3 mm beads stand out past the 2 mm walls.
      await page.click('#viewWidth');
      if ((await page.getAttribute('#viewWidth', 'aria-pressed')) !== 'true') failures.push(`${name}: the bead view didn't switch on`);
      // How see-through: a slider shown with the beads, solid at 100 %.
      if (!(await page.isVisible('#viewBeadOpacity'))) failures.push(`${name}: no bead opacity slider`);
      await page.fill('#viewBeadOpacity', '100');
      await page.click('button[data-view="front"]');
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-beads.png`) });
      await page.click('button[data-view="iso"]');
      await page.fill('#viewBeadOpacity', '40');
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-beads-3d.png`) });
      await page.click('#viewWidth');
      if (await page.isVisible('#viewBeadOpacity')) failures.push(`${name}: the opacity slider stays without the beads`);
      // The toolpath coloured by speed, with its legend; then by layer height (the lid's thinner
      // disc beads make a range).
      await page.selectOption('#viewColor', 'speed');
      if ((await page.textContent('#legendLabel')) !== 'Speed (mm/s)') failures.push(`${name}: legend: ${await page.textContent('#legendLabel')}`);
      await page.selectOption('#viewColor', 'layer');
      const [lo, hi] = [await page.inputValue('#legendMin'), await page.inputValue('#legendMax')];
      if (!(Number(lo.replace(',', '.')) < Number(hi.replace(',', '.')))) failures.push(`${name}: layer-height legend ${lo}..${hi}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-layers.png`) });
      await page.selectOption('#viewColor', 'height');
      // Print progress: half way, the nozzle's place and its move; at the end, nothing.
      // The colour range set by hand: typed ends, then back to automatic.
      const autoMax = await page.inputValue('#legendMax');
      await page.fill('#legendMax', '50');
      await page.press('#legendMax', 'Enter');
      if (!(await page.isVisible('#legendAuto'))) failures.push(`${name}: no way back to the automatic colour range`);
      if (!/^50[.,]0$/.test(await page.inputValue('#legendMax'))) failures.push(`${name}: legend max: ${await page.inputValue('#legendMax')}`);
      await page.click('#legendAuto');
      if ((await page.inputValue('#legendMax')) !== autoMax) failures.push(`${name}: the automatic range didn't come back: ${await page.inputValue('#legendMax')}`);
      // Print progress, from both ends: the slider keeps its length whatever is shown.
      const hud = await page.textContent('#hud');
      const barWidth = async () => (await page.locator('#scrubRange').boundingBox())?.width;
      const fullWidth = await barWidth();
      const scrubTo = (f, id = 'scrub') =>
        page.evaluate(([f, id]) => { const s = document.getElementById(id); s.value = String(Math.round(Number(s.max) * f)); s.dispatchEvent(new Event('input')); }, [f, id]);
      await scrubTo(0.5);
      if (!/Z [\d.,]+ mm/.test(await page.textContent('#hud'))) failures.push(`${name}: half way: "${await page.textContent('#hud')}"`);
      if ((await barWidth()) !== fullWidth) failures.push(`${name}: the progress bar changed length`);
      await scrubTo(1);
      await scrubTo(0.8, 'scrubFrom');
      if (/Z [\d.,]+ mm/.test(await page.textContent('#hud'))) failures.push(`${name}: a nozzle with only the start moved: "${await page.textContent('#hud')}"`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-from.png`) });
      await scrubTo(0, 'scrubFrom');
      // Played back like a video: the end handle moves on by itself, the print time shows, and
      // the bead under the nozzle is outlined; pause stops it.
      await scrubTo(0.3);
      await page.selectOption('#scrubSpeed', '50');
      await page.click('#scrubPlay');
      await page.waitForTimeout(700);
      await page.click('#scrubPlay');
      const played = await page.evaluate(() => Number(document.getElementById('scrub').value) / Number(document.getElementById('scrub').max));
      if (!(played > 0.31)) failures.push(`${name}: playing didn't move the print on (${played})`);
      if (!/ of \d/.test(await page.textContent('#hud'))) failures.push(`${name}: no print time while playing: "${await page.textContent('#hud')}"`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-playing.png`) });
      // The beads simulated (how the plastic actually lies): the Print tab says what it found,
      // the squish colours show where; off again for the rest.
      await page.click('#viewSim');
      await page.waitForFunction(() => /Simulated:/.test(document.getElementById('checks').textContent), null, { timeout: 30000 }).catch(() => failures.push(`${name}: the simulation's findings aren't in the checks`));
      await page.selectOption('#viewColor', 'squish');
      if (!/^Squish/.test(await page.textContent('#legendLabel'))) failures.push(`${name}: squish legend: ${await page.textContent('#legendLabel')}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-simulated.png`) });
      await page.selectOption('#viewColor', 'height');
      await page.click('#viewSim');
      await page.waitForFunction(() => document.getElementById('viewSim').getAttribute('aria-pressed') === 'false', null, { timeout: 5000 });
      // The nozzle along the wall: the engine works the wall's direction out only then (a run
      // of its own), and the beads stand along it; upright again for the rest.
      await page.selectOption('#viewNozzle', 'wall');
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
      await page.waitForTimeout(300);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-along-wall.png`) });
      await page.selectOption('#viewNozzle', 'upright');
      // Fit: what's shown of the toolpath fills the view.
      await page.click('#viewFit');
      await scrubTo(1);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-progress.png`) });
      await scrubTo(1);
      const noTime = (t) => t.replace(/ · [\d.,]+ ms$/, '');
      if (noTime(await page.textContent('#hud')) !== noTime(hud)) failures.push(`${name}: the stats line didn't come back: "${await page.textContent('#hud')}"`);
      await page.click('#tab-print');
      const partTitles = await page.locator('#stats .part-title').allTextContents();
      if (partTitles.join() !== 'base,lid') failures.push(`${name}: the Print tab's parts: ${partTitles.join()}`);
      // Each part's bead cross-sections, to scale: the container all the walls' 2 × 0.6 mm, the
      // lid's disc its own 3 × 0.3 mm easing into the skirt's 2 × 0.6.
      const beadTitles = await page.locator('#beads .bead-title').allTextContents();
      if (beadTitles.length !== 2 || !/^base/.test(beadTitles[0]) || !/^lid/.test(beadTitles[1])) failures.push(`${name}: the bead groups: ${beadTitles.join(' / ')}`);
      const groupBeads = async (k) => (await page.locator('#beads .bead-group').nth(k).locator('figcaption').allTextContents()).join(' | ');
      const [baseBeads, lidBeads] = [await groupBeads(0), await groupBeads(1)];
      if (!/^2 × 0\.6 mm/.test(baseBeads) || baseBeads.includes('|')) failures.push(`${name}: the container's beads: ${baseBeads}`);
      if (!lidBeads.includes('2 × 0.6 mm') || !lidBeads.includes('3 × 0.3 mm')) failures.push(`${name}: the lid's beads: ${lidBeads}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-shaker-print.png`), fullPage: name === 'phone' });

      // The lamp builder in the plan: shades added with the add buttons (a part line, its own
      // fold-out and G-code file), changed and removed from the selected shade's bar.
      await page.click('#tab-settings');
      await pickTemplate(page, 'lamp');
      if (await page.isVisible('#replaceConfirm')) await page.click('#replaceYes');
      await page.waitForFunction(() => document.getElementById('projectName').textContent === 'Lamp', null, { timeout: 15000 });
      const ready = () => page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      const recipeHas = (re, has = true) => page.waitForFunction(([src, flags, want]) => new RegExp(src, flags).test(document.getElementById('recipe').value) === want, [re.source, re.flags, has], { timeout: 15000 }).then(() => true, () => false);
      const partLines = () => page.evaluate(() => (document.getElementById('recipe').value.match(/^part .*$/gm) || []).join(' / '));
      const barFor = () => page.locator('#plan .plan-bar').getAttribute('aria-label', { timeout: 3000 }).catch(() => null);
      const barIs = (part) => page.waitForFunction((p) => document.querySelector('#plan .plan-bar')?.getAttribute('aria-label') === p, part, { timeout: 15000 }).then(() => true, () => false);
      await ready();
      await page.click('#viewPlan');
      // One shade: its add buttons show, up and down at every free face (start outside, end
      // inside and outside, and the holder's thread past the start's end), each with its arrow.
      const ways = await page.locator('#plan .plan-add-btn').evaluateAll((b) => b.map((x) => `${x.dataset.port}:${x.dataset.way}`).sort().join());
      if (ways !== 'main.end_in:down,main.end_in:up,main.end_out:down,main.end_out:up,main.socket_out:down,main.socket_out:up,main.start_out:down,main.start_out:up') failures.push(`${name}: the plan's add buttons: ${ways}`);
      // Measured once the plan has settled (it draws again when its size settles; the buttons of
      // a drawing just replaced measure 0).
      const tooSmall = () => [...document.querySelectorAll('#plan .plan-add-btn')].filter((x) => x.getBoundingClientRect().width < 40 || x.getBoundingClientRect().height < 40).length;
      const settled = () => [...document.querySelectorAll('#plan .plan-add-btn')].every((x) => x.getBoundingClientRect().width >= 40 && x.getBoundingClientRect().height >= 40);
      await page.waitForFunction(settled, null, { timeout: 5000, polling: 100 }).catch(() => {});
      const small = await page.evaluate(tooSmall);
      if (small) failures.push(`${name}: ${small} add buttons are smaller than 40 px`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-plan.png`) });
      // The plan's marks lead to the settings that drive each piece (the shade's fillet): a mark
      // with on/off settings (a pattern on it) gets its own bar of them, its name leading on.
      await page.locator('.plan-mark[aria-label^="Fillet"]').dispatchEvent('click');
      if (!(await barIs('Fillet · main'))) failures.push(`${name}: the fillet's mark has no bar (bar: ${await barFor()})`);
      await page.click('#plan .plan-bar .plan-bar-name');
      if (!(await page.isVisible('[id="set-main.fillet"]'))) failures.push(`${name}: the fillet's mark didn't lead to its setting`);
      // A pattern on the fillet and the shade, from their marks' bars: the pattern's own mark shows.
      await page.click('#plan .plan-bar button[data-set="main.pattern_fillet"]');
      if (!(await recipeHas(/pattern_fillet: true/))) failures.push(`${name}: the fillet's pattern: ${await partLines()}`);
      await ready();
      await page.locator('.plan-mark[aria-label^="Shade"]').dispatchEvent('click');
      await page.click('#plan .plan-bar button[data-set="main.pattern_shade"]');
      if (!(await recipeHas(/pattern_shade: true/))) failures.push(`${name}: the shade's pattern: ${await partLines()}`);
      await ready();
      if (!(await page.locator('.plan-mark[aria-label^="Pattern"]').count())) failures.push(`${name}: no mark for the pattern`);
      if (!(await barIs('Shade · main'))) failures.push(`${name}: the shade's bar went away (bar: ${await barFor()})`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-pattern.png`) });
      // Off again, and done: the shade's own bar.
      await page.click('#plan .plan-bar button[data-set="main.pattern_shade"]');
      await ready();
      await page.locator('.plan-mark[aria-label^="Fillet"]').dispatchEvent('click');
      await page.click('#plan .plan-bar button[data-set="main.pattern_fillet"]');
      await ready();
      await page.click('#plan .plan-bar .close');
      if (!(await barIs('main'))) failures.push(`${name}: the fillet's mark didn't select main (bar: ${await barFor()})`);
      // One tap: a shade outside main's end, going up; it arrives selected. Where the pairs
      // don't fit (a phone), main's end has a small `+` that opens into its pair first.
      const endMore = page.locator('#plan .plan-add-more[data-port="main.end_out"]');
      if (await endMore.count()) {
        if (await page.locator('#plan .plan-add:not(.folded)').count()) failures.push(`${name}: folded and open add buttons mixed`);
        await endMore.click();
      }
      await page.click('#plan .plan-add-btn[data-port="main.end_out"][data-way="up"]');
      if (!(await recipeHas(/^part cone = shade\(.*direction: "up".*mount: main\.end_out|^part cone = shade\(.*mount: main\.end_out.*direction: "up"/m))) failures.push(`${name}: the add button's shade: ${await partLines()}`);
      await ready();
      if (!(await barIs('cone'))) failures.push(`${name}: the new shade isn't selected (bar: ${await barFor()})`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-added.png`) });
      // Its shape from the bar: just added, it becomes a tube, named as one.
      await page.selectOption('#plan .plan-bar select[data-set="shape"]', 'tube');
      if (!(await recipeHas(/^part tube = shade\(.*shape: "tube"/m)) || !(await recipeHas(/^part cone/m, false))) failures.push(`${name}: the shape from the bar: ${await partLines()}`);
      await ready();
      if (!(await barIs('tube'))) failures.push(`${name}: the tube isn't selected (bar: ${await barFor()})`);
      const shown = () => page.waitForFunction(() => document.querySelectorAll('#settings details.part').length === 2 && document.querySelectorAll('#plan .plan-part').length === 2, null, { timeout: 15000 }).then(() => true, () => false);
      if (!(await shown())) failures.push(`${name}: the lamp's parts: ${await page.locator('#settings details.part').count()} fold-outs, ${await page.locator('#plan .plan-part').count()} in the plan`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-tube.png`) });
      // Inside the tube's end, going down; flipped up from the bar; removed from the bar.
      await page.click('#plan .plan-add-btn[data-port="tube.end_in"][data-way="down"]');
      if (!(await recipeHas(/^part cone = shade\(.*mount: tube\.end_in/m))) failures.push(`${name}: inside the tube: ${await partLines()}`);
      await ready();
      if (!(await barIs('cone'))) failures.push(`${name}: the shade inside isn't selected (bar: ${await barFor()})`);
      await page.click('#plan .plan-bar button[data-set="direction"]');
      if (!(await recipeHas(/^part cone = shade\(.*direction: "up"/m))) failures.push(`${name}: flipped up: ${await partLines()}`);
      await ready();
      if (!(await barIs('cone'))) failures.push(`${name}: the flipped shade isn't selected (bar: ${await barFor()})`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-inside.png`) });
      // Taken apart: the assembly row plays the cone (inside the tube's end) off, then the tube;
      // Exploded is the end of it, and the plan shows them apart; back together, as they were.
      if (!(await page.isVisible('#viewAssembly'))) failures.push(`${name}: no assembly row for a lamp of three shades`);
      await page.click('#asmExplode');
      const apart = () => page.evaluate(() => [...document.querySelectorAll('#plan .plan-part[transform]')].map((g) => g.getAttribute('data-part')).sort().join());
      if ((await apart()) !== 'cone,tube' || (await page.getAttribute('#asmExplode', 'aria-pressed')) !== 'true') failures.push(`${name}: exploded, the plan moved: ${await apart()}`);
      if (await page.locator('#plan .plan-add-btn').count()) failures.push(`${name}: add buttons while it's apart`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-exploded.png`) });
      // The picture is what's shown: here, the plan taken apart.
      const planPicture = await saveFrom(page, '#viewSnap');
      if (planPicture.data.subarray(1, 4).toString() !== 'PNG') failures.push(`${name}: the plan's picture: ${planPicture.name}`);
      await page.click('#asmPlay');
      await page.waitForFunction(() => document.getElementById('asmRange').value === '0', null, { timeout: 20000 }).catch(() => failures.push(`${name}: playing it back together didn't end together`));
      if (await apart()) failures.push(`${name}: back together, still apart: ${await apart()}`);
      await page.click('#plan .plan-bar .remove');
      if (!(await recipeHas(/^part cone/m, false))) failures.push(`${name}: removed from the bar: ${await partLines()}`);
      await ready();
      if (!(await page.waitForSelector('#plan .plan-bar', { state: 'detached', timeout: 15000 }).then(() => true, () => false))) failures.push(`${name}: the bar stays for a removed shade`);
      // Tapping a shade selects it (its bar), tapping nothing deselects.
      await page.locator('#plan .plan-part[data-part="tube"] .plan-label').click();
      if (!(await barIs('tube'))) failures.push(`${name}: tapping the tube selected ${await barFor()}`);
      // A setting moved from the bar is written into the shade's line, and nothing else is.
      await page.click('#plan .plan-bar button[data-set="wide_down"]');
      if (!(await recipeHas(/^part tube = shade\(direction: "up", mount: main\.end_out, shape: "tube", wide_down: true\)$/m))) failures.push(`${name}: a switch from the bar: ${await partLines()}`);
      await ready();
      await page.click('#plan .plan-bar button[data-set="wide_down"]');
      await ready();
      await page.mouse.click(...(await page.locator('#plan').boundingBox().then((b) => [b.x + 6, b.y + 6])));
      if (!(await page.waitForSelector('#plan .plan-bar', { state: 'detached', timeout: 5000 }).then(() => true, () => false))) failures.push(`${name}: tapping nothing kept the selection`);
      // Two shades, neither selected: a small `+` at every free port, each opening into its pair.
      // (Once the plan has settled: the same count twice, a moment apart.)
      let more = -1;
      for (let tries = 0; tries < 20; tries++) {
        const now = await page.locator('#plan .plan-add-more').count();
        if (now === more) break;
        more = now;
        await page.waitForTimeout(300);
      }
      if (more < 2 || (await page.locator('#plan .plan-add-btn[data-way]').count())) failures.push(`${name}: none selected, the add buttons: ${more} small, ${await page.locator('#plan .plan-add-btn[data-way]').count()} pairs`);
      await page.click('#plan .plan-add-more[data-port="tube.end_in"]');
      const opened = await page.locator('#plan .plan-add.open .plan-add-btn[data-port="tube.end_in"]').evaluateAll((b) => b.map((x) => x.dataset.way).join());
      if (opened !== 'up,down' || (await page.locator('#plan .plan-add-more').count()) !== more - 1) failures.push(`${name}: the small + opened into: ${opened}, ${await page.locator("#plan .plan-add-more").count()} of ${more} still small`);
      // The cordless kit in the base: shown with its bar, at either end, and hidden again.
      await page.click('#plan .plan-kit-btn');
      if (!(await page.locator('#plan .plan-kit-board').count()) || (await page.locator('#plan .plan-kit-check').count()) !== 3) failures.push(`${name}: the cordless kit: ${await page.locator('#plan .plan-kit-bar').textContent().catch(() => 'no bar')}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-kit.png`) });
      if (await page.locator('#plan .plan-cable').count()) failures.push(`${name}: the cable shows with the cordless kit`);
      await page.selectOption('#plan .plan-kit-bar select', 'top');
      if ((await page.inputValue('#plan .plan-kit-bar select')) !== 'top' || !(await page.locator('#plan .plan-kit-board').count())) failures.push(`${name}: the kit at the top`);
      await page.selectOption('#plan .plan-kit-bar select', 'bottom');
      await page.click('#plan .plan-kit-btn');
      if (await page.locator('#plan .plan-kit').count()) failures.push(`${name}: the kit still shows`);
      // A shade hidden from the 3D view is faint in the plan, without add buttons.
      await page.click('#viewParts button:text("tube")');
      if (!(await page.locator('#plan .plan-part[data-part="tube"].off').count()) || (await page.locator('#plan .plan-add-btn[data-port^="tube."]').count())) failures.push(`${name}: the hidden tube in the plan`);
      await page.click('#viewParts button:text("tube")');
      // The prints overview: a card per part, its G-code from there; the tube closed prints its
      // disc down (no flip).
      await page.click('#viewPrints');
      if ((await page.locator('#printsStrip .print-card').count()) !== 2) failures.push(`${name}: the prints overview's cards: ${await page.locator('#printsStrip .print-card').allTextContents()}`);
      const plate = await saveFrom(page, '#printsStrip .print-card:has-text("tube") .print-gcode');
      if (!plate.name.endsWith('-tube.gcode') || !plate.data.toString('utf8').includes('G1 ')) failures.push(`${name}: the tube's G-code from its card: ${plate.name}`);
      await page.click('#tab-settings');
      await openGroups(page);
      await page.check('[id="set-tube.closed"]');
      if (!(await recipeHas(/^part tube = shade\(.*closed: true/m))) failures.push(`${name}: closing the tube: ${await partLines()}`);
      await ready();
      if (!(await page.locator('#printsStrip .print-card:has-text("tube") button:text("Disc down")').count())) failures.push(`${name}: the closed tube's card: ${await page.locator('#printsStrip').textContent()}`);
      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}-lamp-prints.png`) });
      await page.uncheck('[id="set-tube.closed"]');
      await ready();
      await page.click('#viewPrints');
      // Custom colours: a colour and an opacity per shade, for simple renders.
      await page.selectOption('#viewColor', 'custom');
      if ((await page.locator('#viewColors input[type="color"]').count()) !== 2) failures.push(`${name}: custom colours for ${await page.locator('#viewColors input[type="color"]').count()} parts`);
      if (await page.isVisible('#viewLegend')) failures.push(`${name}: the legend shows in the custom colours`);
      // The view as a picture, and the colours in the project file.
      const picture = await saveFrom(page, '#viewSnap');
      if (!picture.name.endsWith('.png') || picture.data.subarray(1, 4).toString() !== 'PNG') failures.push(`${name}: the view's picture: ${picture.name}`);
      const withColors = await saveFrom(page, '#saveProject');
      if (!/^#~ colors \{.*"custom":true/m.test(withColors.data.toString('utf8'))) failures.push(`${name}: the project file has no colours`);
      await page.selectOption('#viewColor', 'height');
      if (await page.isVisible('#viewColors')) failures.push(`${name}: the custom colours stay after leaving them`);
      await page.click('#tab-print');
      const lampParts = await page.locator('#stats .part-title').allTextContents();
      if (lampParts.join() !== 'main,tube') failures.push(`${name}: the lamp's G-code parts: ${lampParts.join()}`);
      await page.click('#tab-settings');
      await page.click('#settings .remove-part:text("Remove tube")');
      await page.waitForFunction(() => !/^part tube/m.test(document.getElementById('recipe').value), null, { timeout: 15000 });
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 15000 });
      await page.click('button[data-mode="both"]');

      const overflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
      if (overflow) failures.push(`${name}: page scrolls sideways`);

      if (shots) await page.screenshot({ path: path.join(shots, `smoke-${name}.png`), fullPage: name === 'phone' });
      console.log(`${name}: ${await status()} · ${await page.textContent('#hud')}`);
      await ctx.close();
    }

    // A project left on the device from an older version of its template (here the shaker
    // with its old step out to the fillet, and the line width changed): the app offers the
    // current template and carries the setting over.
    {
      const current = fs.readFileSync(path.join(root, 'templates/salt-shaker.easycad'), 'utf8');
      const older = current
        .replace('c_disc    = link_rings(reverse(c_rings), "spiral", line)', 'c_disc    = polyline(flatten([vertices(link_rings(reverse(c_rings), "spiral", line)), [point(0, flat_r)]]))')
        .replace(/^(param line\s+=) 2 mm/m, '$1 2.4 mm');
      if (older === current || !/^param line\s+= 2\.4 mm/m.test(older)) failures.push('update test: the older recipe is the same as the current one');
      const ctx = await browser.newContext({ viewport: { width: 1366, height: 860 } });
      await ctx.addInitScript((source) => {
        if (!sessionStorage.getItem('seeded')) {
          localStorage.setItem('easycad.project', JSON.stringify({ source, printer: 'p1p' }));
          sessionStorage.setItem('seeded', '1');
        }
      }, older);
      const page = await ctx.newPage();
      page.on('pageerror', (e) => failures.push(`update: page error: ${e.message}`));
      await page.goto(url);
      await page.waitForFunction(() => !document.getElementById('templateUpdate').hidden, null, { timeout: 30000 }).catch(() => failures.push('update: no offer to update the older shaker'));
      if (!/differs from the current “Salt & pepper shaker” template/.test(await page.textContent('#templateUpdateText'))) failures.push(`update: ${await page.textContent('#templateUpdateText')}`);
      if (shots) await page.screenshot({ path: path.join(shots, 'smoke-update-offer.png') });
      await page.click('#templateUpdateYes');
      await page.waitForFunction(() => /carried over/.test(document.getElementById('templateUpdated').textContent), null, { timeout: 30000 }).catch(() => failures.push('update: no word that it was updated'));
      const recipe = await page.inputValue('#recipe');
      if (!recipe.includes('c_disc    = link_rings(reverse(c_rings), "spiral", line)')) failures.push('update: the recipe is still the older one');
      if (!/^param line\s+= 2\.4 mm/m.test(recipe)) failures.push(`update: the line width didn't carry over: ${(recipe.match(/^param line.*$/m) || [''])[0]}`);
      // Up to date now: after a reload there's nothing to offer.
      await page.reload();
      await page.waitForFunction(() => /Engine ready/.test(document.getElementById('status').textContent), null, { timeout: 30000 });
      await page.waitForTimeout(1500);
      if (!(await page.locator('#templateUpdate').isHidden())) failures.push('update: offered again after updating');
      console.log('update: an older shaker was brought up to date, its line width kept');

      // Saved, the project file starts with a note for whoever (or whichever AI) gets it; opened
      // again, the note is left out, so it's still the same recipe and still up to date.
      const saved = await saveFrom(page, '#saveProject');
      const file = saved.data.toString('utf8');
      if (!/^#\| EasyCAD project \(http/.test(file) || !file.includes('Copy for AI')) failures.push(`save: no note at the top of the project file: ${file.slice(0, 80)}`);
      const before = await page.inputValue('#recipe');
      if (!file.endsWith(before)) failures.push('save: the file is not the note plus the recipe');
      await page.setInputFiles('#projectFile', { name: saved.name, mimeType: 'text/plain', buffer: saved.data });
      await page.waitForTimeout(1500);
      if ((await page.inputValue('#recipe')) !== before) failures.push('save: opening the saved file changed the recipe (the note stayed in?)');
      if (!(await page.locator('#templateUpdate').isHidden())) failures.push('save: opening the saved file offers a template update');
      // The printer's settings go with the file: changed on the device since, opening the file
      // brings back the ones it was saved with.
      const printerLine = (file.match(/^#~ printer (.*)$/m) || [])[1];
      const savedTravel = printerLine ? JSON.parse(printerLine).settings?.travelSpeed : undefined;
      if (typeof savedTravel !== 'number') failures.push(`save: no printer settings in the project file: ${printerLine}`);
      await page.click('#tab-print');
      if (!(await page.isVisible('#printerSettings input'))) await page.click('#panel-print summary');
      await page.fill('#printer-travelSpeed', String(savedTravel + 15));
      await page.dispatchEvent('#printer-travelSpeed', 'change');
      await page.setInputFiles('#projectFile', { name: saved.name, mimeType: 'text/plain', buffer: saved.data });
      await page
        .waitForFunction((t) => document.getElementById('printer-travelSpeed').value === String(t), savedTravel, { timeout: 15000 })
        .catch(async () => failures.push(`save: opening the file didn't bring back its travel speed (${savedTravel}): ${await page.inputValue('#printer-travelSpeed')}`));
      await page.click('#tab-settings');
      // A slider moved since: Save writes it in. A name typed by Save names both files.
      await openGroups(page);
      await page.fill('#set-line', '2,2');
      await page.dispatchEvent('#set-line', 'change');
      await page.waitForFunction(() => /^param line\s+= 2\.2 mm/m.test(document.getElementById('recipe').value), null, { timeout: 15000 }).catch(() => failures.push('save: the slider move did not reach the recipe'));
      await page.fill('#saveName', 'My shaker v2');
      const named = await saveFrom(page, '#saveProject');
      if (named.name !== 'My shaker v2.easycad') failures.push(`save: the project saved as ${named.name}`);
      if (!/^param line\s+= 2\.2 mm/m.test(named.data.toString('utf8'))) failures.push(`save: the moved slider isn't in the saved project: ${(named.data.toString('utf8').match(/^param line.*$/m) || [''])[0]}`);
      const settingsSaved = await saveFrom(page, '#saveSettings');
      if (settingsSaved.name !== 'My shaker v2-settings.json') failures.push(`save: the settings saved as ${settingsSaved.name}`);
      const settingsFile = JSON.parse(settingsSaved.data.toString('utf8'));
      if (!/project file/.test(settingsFile.about || '') || typeof settingsFile.values !== 'object') failures.push(`save: the settings file has no note: ${JSON.stringify(settingsFile).slice(0, 120)}`);
      if (!settingsFile.printerSettings || settingsFile.printerSettings.printer !== settingsFile.printer || typeof settingsFile.printerSettings.settings !== 'object') failures.push(`save: the settings file has no printer settings: ${JSON.stringify(settingsFile.printerSettings).slice(0, 120)}`);
      await ctx.close();
    }
  } catch (err) {
    failures.push(String(err && err.stack ? err.stack : err));
  } finally {
    if (browser) await browser.close();
    server.kill();
  }
  if (failures.length) {
    console.error(failures.join('\n'));
    process.exit(1);
  }
  console.log('smoke test passed');
})();
