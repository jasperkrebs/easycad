#!/usr/bin/env node
// Why the Template change workflow refuses a template, in a line or two, from the output of the
// check it failed (`cargo test`, on stdin): what each failed test said, without the test runner's
// own lines and colours. The answer goes on the issue, and the app shows it.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** @param {string} output @returns {string} */
export function refusal(output) {
  const lines = output.replace(/\u001b\[[0-9;]*m/g, '').split('\n');
  const said = [];
  for (let i = 0; i < lines.length; i++) {
    if (!/^thread '.*' (\(\d+\) )?panicked at /.test(lines[i])) continue;
    while (++i < lines.length && lines[i].trim() && !/^(note:|\s+left:|\s*right:|stack backtrace)/.test(lines[i])) {
      said.push(lines[i].replace(/^assertion .* failed: /, '').trim());
    }
  }
  return said.join('\n').slice(0, 1500) || 'the check itself didn’t run through, so this says nothing about the template.';
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) console.log(refusal(readFileSync(0, 'utf8')));
