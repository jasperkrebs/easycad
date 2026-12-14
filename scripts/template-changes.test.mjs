// Template changes from the app (web/js/template-changes.js, scripts/template-change.mjs).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, writeFileSync, existsSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { applyChange, changeIssue, changeStatus, indexText, packFile, parseChange, templateId, unpackFile, withValuesOf } from '../web/js/template-changes.js';
import { parseTemplateIndex } from '../web/js/templates.js';

const vessel = readFileSync(new URL('../fixtures/templates/vessel.easycad', import.meta.url), 'utf8');

test('a template’s file name from its name', () => {
  assert.equal(templateId('Salt & pepper shaker'), 'salt-and-pepper-shaker');
  assert.equal(templateId('  Pedestal table (PD3) '), 'pedestal-table-pd3');
  assert.equal(templateId('Café'), 'cafe');
  assert.equal(templateId('!!!'), '');
});

test('only the values: the template’s recipe with the project’s values', () => {
  const template = 'easycad 0.1\nparam a = 10 mm in 0..20 "A"\nparam b = "x" of ["x", "y z"] "B"\nparam c = 1 "C"\nparam l = [[0, 1], [2, 3]] "L"\nnew_step()\n';
  const project = 'easycad 0.1\nparam a = -12.5 mm in 0..40 "A"\nparam b = "y z" of ["x", "y z"] "B"\nparam gone = 3 "G"\nparam l = [[0, 1], [2, "]"]] "L"\nold_step()\n';
  assert.equal(
    withValuesOf(template, project),
    'easycad 0.1\nparam a = -12.5 mm in 0..20 "A"\nparam b = "y z" of ["x", "y z"] "B"\nparam c = 1 "C"\nparam l = [[0, 1], [2, "]"]] "L"\nnew_step()\n',
  );
  // A real template keeps its text when nothing moved.
  assert.equal(withValuesOf(vessel, vessel), vessel);
});

test('a change travels in an issue and comes back the same', async () => {
  assert.equal(await unpackFile(await packFile(vessel)), vessel);
  const issue = await changeIssue({ action: 'add', id: 'my-vessel', name: 'My vessel', file: vessel });
  assert.equal(issue.title, 'Template: add my-vessel');
  assert.ok(issue.body.length < 20000, `${issue.body.length}`);
  assert.deepEqual(await parseChange(issue.body), { action: 'add', id: 'my-vessel', name: 'My vessel', file: vessel });
  const gone = await changeIssue({ action: 'delete', id: 'vessel', name: 'Vessel', file: '' });
  assert.deepEqual(await parseChange(gone.body), { action: 'delete', id: 'vessel', name: 'Vessel', file: '' });
  assert.equal(await parseChange('please change the vessel'), null);
  await assert.rejects(changeIssue({ action: 'add', id: '../x', name: 'x', file: vessel }));
  // The biggest template still fits.
  const lamp = readFileSync(new URL('../fixtures/templates/lamp.easycad', import.meta.url), 'utf8');
  assert.ok((await changeIssue({ action: 'update', id: 'lamp', name: 'Lamp', file: lamp })).body.length < 60000);
});

test('the template list after a change', () => {
  const index = { templates: [{ id: 'a', name: 'A' }, { id: 'b', name: 'B' }], removed: ['old'] };
  const none = () => false;
  assert.deepEqual(applyChange(index, { action: 'update', id: 'a', name: 'A', file: 'x' }, none), { index, write: true });
  assert.match(applyChange(index, { action: 'update', id: 'z', name: 'Z', file: 'x' }, none).error, /no/);
  const added = applyChange(index, { action: 'add', id: 'c', name: 'C', file: 'x' }, none);
  assert.deepEqual(added.index.templates.map((t) => t.id), ['a', 'b', 'c']);
  assert.match(applyChange(index, { action: 'add', id: 'old', name: 'Old', file: 'x' }, none).error, /exists/);
  assert.match(applyChange(index, { action: 'add', id: 'd', name: 'D', file: 'x' }, () => true).error, /exists/);
  const taken = applyChange(index, { action: 'delete', id: 'a', name: 'A', file: '' }, none);
  assert.deepEqual(taken, { index: { templates: [{ id: 'b', name: 'B' }], removed: ['old', 'a'] }, write: false });
  assert.match(applyChange(taken.index, { action: 'delete', id: 'b', name: 'B', file: '' }, none).error, /last/);
  assert.deepEqual(parseTemplateIndex(indexText(added.index)), added.index.templates);
});

test('where a filed change has got to', () => {
  assert.equal(changeStatus({ state: 'open' }, []).status, 'waiting');
  const live = changeStatus({ state: 'closed' }, [{ body: 'New template “C”. It’s live.\n<!-- easycad-template live: abc1234 -->' }]);
  assert.deepEqual(live, { status: 'live', message: 'New template “C”. It’s live.', version: 'abc1234' });
  assert.equal(changeStatus({ state: 'closed' }, [{ body: 'Not published: x.\n<!-- easycad-template refused -->' }]).status, 'refused');
  assert.equal(changeStatus({ state: 'closed' }, []).status, 'refused');
});

test('the workflow’s script applies a change to web/templates', async () => {
  const root = mkdtempSync(join(tmpdir(), 'tc-'));
  mkdirSync(join(root, 'scripts'));
  mkdirSync(join(root, 'web'));
  cpSync(new URL('../web/js', import.meta.url), join(root, 'web/js'), { recursive: true });
  cpSync(new URL('../web/templates', import.meta.url), join(root, 'web/templates'), { recursive: true });
  cpSync(new URL('./template-change.mjs', import.meta.url), join(root, 'scripts/template-change.mjs'));
  const run = async (change) => {
    writeFileSync(join(root, 'issue.txt'), (await changeIssue(change)).body);
    try {
      return { code: 0, out: execFileSync('node', [join(root, 'scripts/template-change.mjs'), join(root, 'issue.txt')], { encoding: 'utf8' }) };
    } catch (e) {
      return { code: e.status, out: String(e.stdout) };
    }
  };
  const mine = vessel.replace(/^project ".*"$/m, 'project "My vessel"');
  assert.equal((await run({ action: 'add', id: 'my-vessel', name: 'My vessel', file: mine })).code, 0);
  assert.equal(readFileSync(join(root, 'web/templates/my-vessel.easycad'), 'utf8'), mine);
  const index = () => JSON.parse(readFileSync(join(root, 'web/templates/index.json'), 'utf8'));
  assert.equal(index().templates.at(-1).name, 'My vessel');
  assert.equal((await run({ action: 'add', id: 'my-vessel', name: 'My vessel', file: mine })).code, 2);
  assert.equal((await run({ action: 'update', id: 'vessel', name: 'Vessel', file: 'not a recipe' })).code, 2);
  assert.equal((await run({ action: 'delete', id: 'my-vessel', name: 'My vessel', file: '' })).code, 0);
  assert.ok(!index().templates.some((t) => t.id === 'my-vessel'));
  assert.deepEqual(index().removed, ['my-vessel']);
  assert.ok(existsSync(join(root, 'web/templates/my-vessel.easycad')));
});
