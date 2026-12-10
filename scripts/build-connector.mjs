// Packs the EasyCAD connector's desktop extension: web/connector/easycad.mcpb, a zip of its
// manifest and launcher (the connector itself is fetched from the site by the launcher, so this
// file changes only when the launcher or the manifest does). The site serves it for download.
//
//   node scripts/build-connector.mjs          # writes it
//   node scripts/build-connector.mjs --check  # fails when it's out of date (CI, via the tests)

import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { zipFiles } from '../web/js/batch.js';

const dir = new URL('../web/connector/', import.meta.url);
const out = new URL('easycad.mcpb', dir);

/** The extension's bytes, the same every time (a fixed date in the zip). */
export function packed() {
  const files = [
    { path: 'manifest.json', bytes: readFileSync(new URL('manifest.json', dir)) },
    { path: 'server/launcher.mjs', bytes: readFileSync(new URL('launcher.mjs', dir)) },
  ].map((f) => ({ path: f.path, bytes: new Uint8Array(f.bytes) }));
  return zipFiles(files, new Date(2026, 11, 10, 12, 0, 0));
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split(/[\\/]/).pop() || '')) {
  const bytes = packed();
  if (process.argv.includes('--check')) {
    const same = existsSync(out) && Buffer.compare(Buffer.from(bytes), readFileSync(out)) === 0;
    if (!same) {
      console.error('web/connector/easycad.mcpb is out of date: run node scripts/build-connector.mjs');
      process.exit(1);
    }
    console.log('easycad.mcpb up to date');
  } else {
    writeFileSync(out, bytes);
    console.log(`wrote web/connector/easycad.mcpb (${bytes.length} bytes)`);
  }
}
