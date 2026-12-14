#!/usr/bin/env node
// Applies a template change filed from the app (docs/templates.md) to web/templates/: run by the
// Template change workflow on one issue's text.
//
//   node scripts/template-change.mjs <file with the issue's body>
//
// Writes the template file and web/templates/index.json, and prints one line saying what it did.
// A change that can't be made prints the reason and exits with 2 (nothing written).
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { applyChange, indexText, parseChange } from '../web/js/template-changes.js';
import { withoutPrinter } from '../web/js/templates.js';

const dir = new URL('../web/templates/', import.meta.url);
const refuse = (why) => {
  console.log(why);
  process.exit(2);
};

const change = await parseChange(readFileSync(process.argv[2], 'utf8')).catch(() => null);
if (!change) refuse('This isn’t a template change from the app.');
if (change.action !== 'delete') {
  const { text } = withoutPrinter(change.file);
  if (!/^\s*(#.*\n\s*)*easycad\s+0\.\d/.test(text)) refuse('The file isn’t an EasyCAD recipe.');
}
const index = JSON.parse(readFileSync(new URL('index.json', dir), 'utf8'));
const out = applyChange(index, change, (id) => existsSync(new URL(`${id}.easycad`, dir)));
if ('error' in out) refuse(`Not published: ${out.error}.`);
if (out.write) writeFileSync(new URL(`${change.id}.easycad`, dir), change.file.endsWith('\n') ? change.file : `${change.file}\n`);
writeFileSync(new URL('index.json', dir), indexText(out.index));
const done = { update: 'New defaults for', add: 'New template', delete: 'Taken out of the gallery:' }[change.action];
console.log(`${done} “${change.name}” (${change.id}).`);
