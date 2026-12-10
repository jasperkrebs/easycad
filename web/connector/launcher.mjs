// The EasyCAD connector's launcher: what the desktop extension (easycad.mcpb) runs.
//
// Each time Claude starts the connector, it fetches the newest connector from the live site
// (connector/easycad-mcp.mjs) and runs it: so the connector updates itself with every deploy of
// the app, and the extension never needs installing again. Offline, it runs the copy it fetched
// last (~/.easycad/easycad-mcp.mjs). docs/agents.md.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const SITE = process.env.EASYCAD_URL || 'https://jasperkrebs.github.io/easycad/';
const dir = path.join(os.homedir(), '.easycad');
const file = path.join(dir, 'easycad-mcp.mjs');

try {
  const r = await fetch(new URL(`connector/easycad-mcp.mjs?t=${Date.now()}`, SITE), { signal: AbortSignal.timeout(15000) });
  const text = r.ok ? await r.text() : '';
  // Only the connector (not an error page) replaces the copy kept.
  if (text.startsWith('// EASYCAD-CONNECTOR')) {
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(`${file}.new`, text);
    fs.renameSync(`${file}.new`, file);
  } else process.stderr.write(`[easycad] couldn't update the connector (${r.status}): running the one kept\n`);
} catch (err) {
  process.stderr.write(`[easycad] offline (${err.message}): running the connector kept\n`);
}

if (!fs.existsSync(file)) {
  process.stderr.write(`[easycad] no connector yet: it's fetched from ${SITE} the first time, online\n`);
  process.exit(1);
}
const { serve } = await import(`${pathToFileURL(file).href}?v=${fs.statSync(file).mtimeMs}`);
serve();
