#!/usr/bin/env node
// Rebuilds this handover's toolpaths from the project, with any of its settings changed: the
// threads' fits above all. It runs EasyCAD's own engine (WebAssembly, no network, no AI), so the
// files are exactly what the app would make.
//
//   node rebuild.mjs                                  # as tuned in tuning.json
//   node rebuild.mjs --set fit=1.5 --set joint_fit=0.3 # change settings (written to tuning.json)
//   node rebuild.mjs --list                           # every setting there is, with its range
//
// Writes, next to this script:
//   Full/<part>.json          each part's bead centreline (format: easycad-beads 1)
//   Test_threads/<part>.json  the same, cut 5 mm above the part's thread (a fit test)
//   threads.json              the threads' diameters as built
//   Preview.html              both parts, coloured by the wall's lean, threads marked
//   project-tuned.easycad     the project with the tuning written in (opens in EasyCAD)
//
// Needs Node 18 or newer. The engine is in ./engine (in the ZIP), or the repository's web/pkg.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const PROJECT = path.join(here, 'mosso-lamp-300.easycad');
const TUNING = path.join(here, 'tuning.json');
const TEST_ABOVE = 5; // mm of the shade kept above a thread in the fit test

// ---- arguments
const args = process.argv.slice(2);
const sets = {};
let list = false;
for (let i = 0; i < args.length; i++) {
  if (args[i] === '--list') list = true;
  else if (args[i] === '--set' && args[i + 1]) {
    const [k, ...v] = args[++i].split('=');
    sets[k] = parse(v.join('='));
  } else {
    console.error(`unknown argument: ${args[i]}\n(see the top of rebuild.mjs)`);
    process.exit(2);
  }
}

function parse(v) {
  if (v === 'true' || v === 'false') return v === 'true';
  const n = Number(v);
  return v.trim() !== '' && Number.isFinite(n) ? n : v;
}

// ---- the engine
const engineDir = [path.join(here, 'engine'), path.join(here, '..', '..', 'web', 'pkg')].find((d) =>
  fs.existsSync(path.join(d, 'easycad_wasm_bg.wasm')),
);
if (!engineDir) {
  console.error('EasyCAD engine not found: expected ./engine/easycad_wasm.js and easycad_wasm_bg.wasm');
  process.exit(1);
}
const engine = await import(path.join(engineDir, 'easycad_wasm.js'));
await engine.default({ module_or_path: fs.readFileSync(path.join(engineDir, 'easycad_wasm_bg.wasm')) });

const source = fs.readFileSync(PROJECT, 'utf8');
const tuning = fs.existsSync(TUNING) ? JSON.parse(fs.readFileSync(TUNING, 'utf8')) : { values: {} };
const values = { ...(tuning.values || {}), ...sets };

// Check every name and value against the project's own settings before building anything.
const plain = engine.evaluate(source, {}, 'preview');
const byName = new Map(plain.params.map((p) => [p.name, p]));
if (list) {
  for (const p of plain.params) {
    const range = p.kind === 'number' ? ` ${p.min}..${p.max}${p.unit ? ' ' + p.unit : ''}` : p.choices.length ? ` one of ${JSON.stringify(p.choices)}` : '';
    console.log(`${p.name} = ${JSON.stringify(p.value)}${range}   ${p.label}`);
  }
  process.exit(0);
}
for (const [k, v] of Object.entries(values)) {
  const p = byName.get(k);
  if (!p) fail(`no setting named "${k}" (node rebuild.mjs --list)`);
  if (p.kind === 'number' && (typeof v !== 'number' || v < p.min || v > p.max)) fail(`${k} must be a number from ${p.min} to ${p.max}, got ${JSON.stringify(v)}`);
  if (p.choices.length && !p.choices.includes(v)) fail(`${k} must be one of ${JSON.stringify(p.choices)}`);
}

const result = engine.evaluate(source, values, 'final');
const errors = result.diagnostics.filter((d) => d.severity === 'error');
if (errors.length) fail(errors.map((d) => `line ${d.line}: ${d.message}`).join('\n'));
for (const d of result.diagnostics) console.warn(`warning, line ${d.line}: ${d.message}`);

// ---- the files
const out = (...p) => path.join(here, ...p);
fs.mkdirSync(out('Full'), { recursive: true });
fs.mkdirSync(out('Test_threads'), { recursive: true });
const value = (name) => result.params.find((p) => p.name === name)?.value;
const parts = [];
result.prints.forEach((print, i) => {
  const file = engine.exportFile(source, values, i ? `beads:${i}` : 'beads', null);
  const text = new TextDecoder().decode(file.data);
  fs.writeFileSync(out('Full', `${print.name}.json`), text);
  const beads = JSON.parse(text);
  const thread = threadOf(beads);
  // The fit test: the same file, cut a little above the thread (a spiral only rises).
  const top = thread.top + TEST_ABOVE;
  const z = beads.columns.indexOf('z');
  const cut = { ...beads, test: `cut at z ${round(top, 2)} mm: the thread and ${TEST_ABOVE} mm of the shade`, points: beads.points.filter((p) => p[z] <= top + 1e-9) };
  cut.stats = statsOf(cut);
  fs.writeFileSync(out('Test_threads', `${print.name}.json`), JSON.stringify(cut, null, 0).replace(/\],\[/g, '],\n['));
  parts.push({ name: print.name, beads, thread, stats: print.stats });
});

// The threads' diameters (nozzle centreline, and the faces a bead's half width either side).
const line = value('line');
const threads = {
  pitch_mm: result.prints[0] ? round(parts[0].beads.points[1][parts[0].beads.columns.indexOf('height')], 3) : null,
  line_mm: line,
  socket: value('socket'),
  socket_fit_mm: value('fit'),
  joint_fit_mm: value('joint_fit'),
  parts: parts.map(({ name, thread }) => ({
    part: name,
    centreline_d_mm: round(2 * thread.r, 3),
    bore_d_mm: round(2 * thread.r - line, 3),
    outside_d_mm: round(2 * thread.r + line, 3),
    from_z_mm: round(thread.bottom, 2),
    to_z_mm: round(thread.top, 2),
    turns: round((thread.top - thread.bottom) / (parts[0].beads.points[1][parts[0].beads.columns.indexOf('height')] || 1), 1),
    hand: thread.hand,
  })),
};
fs.writeFileSync(out('threads.json'), JSON.stringify(threads, null, 2) + '\n');
fs.writeFileSync(out('project-tuned.easycad'), result.source);
fs.writeFileSync(TUNING, JSON.stringify({ about: 'Settings changed from mosso-lamp-300.easycad; node rebuild.mjs --list shows them all', values }, null, 2) + '\n');
fs.writeFileSync(out('Preview.html'), preview(parts, threads, values));

for (const t of threads.parts) {
  console.log(`${t.part}: thread z ${t.from_z_mm}–${t.to_z_mm} mm, nozzle centreline Ø${t.centreline_d_mm}, bore Ø${t.bore_d_mm}, outside Ø${t.outside_d_mm} (${t.hand}-hand)`);
}
for (const p of parts) console.log(`${p.name}: ${p.beads.stats.points} points, ${round(p.beads.stats.height, 1)} mm high, ${round(p.beads.stats.volume / 1000, 1)} cm³`);
console.log(`settings: ${Object.keys(values).length ? JSON.stringify(values) : 'as in the project'}`);

// ---- helpers
function fail(message) {
  console.error(message);
  process.exit(1);
}

function round(v, d) {
  const f = 10 ** d;
  return Math.round(v * f) / f;
}

/** Points, turns, height, length, volume and time of a beads file (as the engine counts them). */
function statsOf(beads) {
  const c = Object.fromEntries(beads.columns.map((k, i) => [k, i]));
  let length = 0, volume = 0, time = 0, height = 0;
  beads.points.forEach((p, i) => {
    height = Math.max(height, p[c.z]);
    if (!i || p[c.travel]) return;
    const q = beads.points[i - 1];
    const seg = Math.hypot(p[c.x] - q[c.x], p[c.y] - q[c.y], p[c.z] - q[c.z]);
    length += seg;
    if (p[c.speed] > 0) {
      time += seg / p[c.speed];
      volume += (p[c.flow] * seg) / p[c.speed];
    }
  });
  const turns = Math.ceil(Math.max(0, ...beads.points.map((p) => p[c.turn])));
  return { points: beads.points.length, layers: turns, height: round(height, 3), length: round(length, 1), volume: round(volume, 1), time: round(time, 1) };
}

/** The thread at the start of a part: the printed points from the first on at its radius. */
function threadOf(beads) {
  const c = Object.fromEntries(beads.columns.map((k, i) => [k, i]));
  const pts = beads.points.filter((p) => !p[c.travel]);
  const r0 = Math.hypot(pts[0][c.x], pts[0][c.y]);
  let last = 0;
  while (last + 1 < pts.length && Math.abs(Math.hypot(pts[last + 1][c.x], pts[last + 1][c.y]) - r0) < 0.05) last++;
  // Which way it winds: counter-clockwise seen from above while rising is a right-hand helix.
  let turn = 0;
  for (let i = 1; i <= last; i++) turn += pts[i - 1][c.x] * pts[i][c.y] - pts[i - 1][c.y] * pts[i][c.x];
  return { r: r0, bottom: pts[0][c.z], top: pts[last][c.z], hand: turn > 0 ? 'right' : 'left' };
}

/** A page with both parts, turnable, coloured by the wall's lean; the threads in their own colour. */
function preview(parts, threads, values) {
  const data = parts.map(({ name, beads, thread }) => {
    const c = Object.fromEntries(beads.columns.map((k, i) => [k, i]));
    const step = Math.max(1, Math.round(beads.points.length / 9000));
    const xyz = [];
    const lean = [];
    beads.points.forEach((p, i) => {
      if (i % step && i !== beads.points.length - 1) return;
      xyz.push(round(p[c.x], 2), round(p[c.y], 2), round(p[c.z], 2));
      const inThread = p[c.z] <= thread.top + 1e-6 && Math.abs(Math.hypot(p[c.x], p[c.y]) - thread.r) < 0.05;
      lean.push(inThread ? -1 : Math.round((Math.acos(Math.max(-1, Math.min(1, p[c.up_z]))) * 180) / Math.PI));
    });
    return { name, xyz, lean, stats: beads.stats };
  });
  const rows = threads.parts
    .map((t) => `<tr><td>${t.part}</td><td>${t.from_z_mm}–${t.to_z_mm}</td><td>${t.centreline_d_mm}</td><td>${t.bore_d_mm}</td><td>${t.outside_d_mm}</td><td>${t.hand}</td></tr>`)
    .join('');
  const tuned = Object.keys(values).length ? Object.entries(values).map(([k, v]) => `${k} = ${v}`).join(', ') : 'as in the project';
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Mosso Lamp 300</title>
<style>
:root{--bg:#f7f6f3;--fg:#1d1d1b;--muted:#6b6a66;--line:#dedbd4;--card:#fff;--thread:#d0442c}
@media (prefers-color-scheme:dark){:root{--bg:#161615;--fg:#ecebe7;--muted:#9c9a94;--line:#33322f;--card:#1f1f1d;--thread:#ff6a4d}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:14px/1.45 system-ui,sans-serif}
main{max-width:1100px;margin:0 auto;padding:16px}
h1{font-size:20px;margin:0 0 4px}p{margin:0 0 12px;color:var(--muted)}
.view{position:relative;background:var(--card);border:1px solid var(--line);border-radius:10px;overflow:hidden}
canvas{display:block;width:100%;height:min(70vh,620px);touch-action:none;cursor:grab}
.bar{display:flex;flex-wrap:wrap;gap:12px;align-items:center;padding:10px 12px;border-top:1px solid var(--line)}
.bar label{display:flex;gap:8px;align-items:center}input[type=range]{width:min(320px,60vw)}
.legend{display:flex;gap:10px;align-items:center;color:var(--muted)}.ramp{width:120px;height:10px;border-radius:5px;background:linear-gradient(90deg,hsl(210 70% 50%),hsl(130 60% 42%),hsl(45 90% 50%),hsl(300 55% 50%))}
.sw{display:inline-block;width:14px;height:10px;border-radius:3px;background:var(--thread)}
table{border-collapse:collapse;width:100%;margin:14px 0;background:var(--card);border:1px solid var(--line);border-radius:10px;overflow:hidden}
th,td{padding:7px 10px;border-bottom:1px solid var(--line);text-align:left;font-variant-numeric:tabular-nums}th{color:var(--muted);font-weight:500}
.wrap{overflow-x:auto}
</style></head><body><main>
<h1>Mosso Lamp 300: bead centrelines</h1>
<p>Both prints as printed, each on its own bed (z up). Drag to turn, wheel or pinch to zoom. Settings: ${tuned}.</p>
<div class="view"><canvas id="c"></canvas>
<div class="bar"><label>Up to <input id="h" type="range" min="0" max="1000" value="1000"><span id="hv"></span></label>
<span class="legend"><span class="sw"></span>thread</span><span class="legend">wall lean 0° <span class="ramp"></span> 65°</span></div></div>
<div class="wrap"><table><thead><tr><th>Part</th><th>Thread z (mm)</th><th>Centreline Ø</th><th>Bore Ø</th><th>Outside Ø</th><th>Hand</th></tr></thead><tbody>${rows}</tbody></table></div>
<p>Pitch ${threads.pitch_mm} mm, line ${threads.line_mm} mm, socket ${threads.socket} with fit ${threads.socket_fit_mm} mm, joint fit ${threads.joint_fit_mm} mm.</p>
</main>
<script>
const PARTS=${JSON.stringify(data)};
const cv=document.getElementById('c'),ctx=cv.getContext('2d'),hs=document.getElementById('h'),hv=document.getElementById('hv');
let yaw=-0.6,pitch=0.35,zoom=1,drag=null;
const gap=40;let off=0;const offs=PARTS.map(p=>{let r=0;for(let i=0;i<p.xyz.length;i+=3)r=Math.max(r,Math.hypot(p.xyz[i],p.xyz[i+1]));const o=off+r;off+=2*r+gap;return {o,r};});
const total=off-gap;const ztop=Math.max(...PARTS.map(p=>p.stats.height));
function col(l){if(l<0)return getComputedStyle(document.documentElement).getPropertyValue('--thread');const t=Math.min(1,l/65);const h=210-t*270;return 'hsl('+((h+360)%360)+' 65% '+(48)+'%)';}
function draw(){const d=devicePixelRatio||1,w=cv.clientWidth,h=cv.clientHeight;cv.width=w*d;cv.height=h*d;ctx.setTransform(d,0,0,d,0,0);ctx.clearRect(0,0,w,h);
const lim=ztop*hs.value/1000;hv.textContent=lim.toFixed(0)+' mm';
const s=zoom*Math.min(w/(total*1.1),h/(ztop*1.6));const cy=Math.cos(yaw),sy=Math.sin(yaw),cp=Math.cos(pitch),sp=Math.sin(pitch);
const P=(x,y,z)=>{x-=total/2;z-=ztop/2;const X=x*cy-y*sy,Y=x*sy+y*cy;return [w/2+X*s,h/2-(z*cp-Y*sp)*s];};
ctx.lineWidth=1.2;ctx.lineCap='round';
PARTS.forEach((p,k)=>{const o=offs[k].o;let prev=null;for(let i=0;i<p.xyz.length;i+=3){const z=p.xyz[i+2];if(z>lim){break;}const q=P(p.xyz[i]+o,p.xyz[i+1],z);if(prev){ctx.strokeStyle=col(p.lean[i/3]);ctx.beginPath();ctx.moveTo(prev[0],prev[1]);ctx.lineTo(q[0],q[1]);ctx.stroke();}prev=q;}
const lab=P(o,0,-12);ctx.fillStyle=getComputedStyle(document.body).color;ctx.font='13px system-ui';ctx.textAlign='center';ctx.fillText(p.name+' · '+p.stats.height.toFixed(0)+' mm',lab[0],lab[1]+14);});}
cv.addEventListener('pointerdown',e=>{drag=[e.clientX,e.clientY];cv.setPointerCapture(e.pointerId);});
cv.addEventListener('pointermove',e=>{if(!drag)return;yaw+=(e.clientX-drag[0])*0.01;pitch=Math.max(-1.4,Math.min(1.4,pitch+(e.clientY-drag[1])*0.01));drag=[e.clientX,e.clientY];draw();});
cv.addEventListener('pointerup',()=>drag=null);
cv.addEventListener('wheel',e=>{e.preventDefault();zoom*=Math.exp(-e.deltaY*0.001);draw();},{passive:false});
hs.addEventListener('input',draw);addEventListener('resize',draw);draw();
</script></body></html>
`;
}
