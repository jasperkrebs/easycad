// Pictures of a project without a graphics card: the engine's mesh drawn in software (a depth
// buffer, each part shaded in its colour) into a PNG. For sketching on the claude.ai connector:
// a 3/4 view, the front, the front cut through the axis (the shades inside each other), the
// top; and sheets of variants side by side, each labelled.

/** Colours for parts without one of their own (the app's look: light, then warm accents). */
export const PALETTE = ['#e8e4dc', '#b5532f', '#f2b65a', '#5c7fa3', '#7a9a62', '#a35c8f', '#4f4f4f'];

/**
 * @typedef {object} Shape the mesh, in mm, z up
 * @property {Float32Array} positions
 * @property {Uint32Array} indices
 * @property {Int32Array | number[]} partRuns pairs (end index, part): triangles before `end` are that part's
 * @property {string[]} colors each part's colour (#rrggbb), by its index; -1 (not a part) is grey
 */

/**
 * A view: where it looks from (degrees round from the front, up from level), and whether the
 * near half is cut away (through the axis, facing the camera).
 * @typedef {{ azimuth: number, elevation: number, cut?: boolean, label?: string }} View
 */

export const VIEWS = {
  'three-quarter': { azimuth: 35, elevation: 20, label: '3/4' },
  front: { azimuth: 0, elevation: 0, label: 'FRONT' },
  cut: { azimuth: 0, elevation: 0, cut: true, label: 'CUT' },
  side: { azimuth: 90, elevation: 0, label: 'SIDE' },
  top: { azimuth: 0, elevation: 89.5, label: 'TOP' },
  below: { azimuth: 25, elevation: -25, label: 'BELOW' },
};

/** #rrggbb to [r, g, b] (0–255); anything else is grey. */
const rgb = (hex) => {
  const m = /^#([0-9a-f]{6})$/i.exec(String(hex));
  if (!m) return [170, 170, 170];
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};

/**
 * Each triangle's part index, from the engine's runs (pairs: end, part).
 * @param {number} triangles
 * @param {ArrayLike<number>} runs
 */
function triangleParts(triangles, runs) {
  const out = new Int16Array(triangles).fill(-1);
  let start = 0;
  for (let k = 0; k + 1 < runs.length; k += 2) {
    const end = Math.min(runs[k], triangles * 3);
    for (let t = Math.ceil(start / 3); t < end / 3; t++) out[t] = runs[k + 1];
    start = Math.max(start, end);
  }
  return out;
}

/**
 * The bounds of the mesh, mm: [min, max] of x, y, z.
 * @param {Float32Array} p
 */
function bounds(p) {
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < p.length; i += 3) {
    for (let a = 0; a < 3; a++) {
      lo[a] = Math.min(lo[a], p[i + a]);
      hi[a] = Math.max(hi[a], p[i + a]);
    }
  }
  return [lo, hi];
}

/**
 * Draws a shape from a view into an RGB image of `w` × `h` (white background), in place.
 * Parallel projection, framed on the whole shape (the same scale from every view when
 * `frame` is given), a light from up left of the camera, both sides of a wall lit.
 * @param {Uint8Array} img RGB, w × h
 * @param {number} w
 * @param {number} h
 * @param {Shape} shape
 * @param {View} view
 * @param {{ x?: number, y?: number, frame?: number }} [at] where in `img` (a cell of a sheet) and the frame's radius, mm
 */
export function draw(img, w, h, shape, view, at = {}) {
  const { positions: p, indices: ix } = shape;
  const [ox, oy] = [at.x || 0, at.y || 0];
  const W = at.x !== undefined ? at.w || w : w;
  const H = at.y !== undefined ? at.h || h : h;
  if (!p.length || !ix.length) return;
  const [lo, hi] = bounds(p);
  const centre = [0, 1, 2].map((a) => (lo[a] + hi[a]) / 2);
  const radius = at.frame || Math.max(1, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2);
  // The camera's axes: forward from the scene towards it; right and up across the picture (z up).
  const az = (view.azimuth * Math.PI) / 180;
  const el = (Math.max(-89.9, Math.min(89.9, view.elevation)) * Math.PI) / 180;
  // From the front is from -y (the app's Front looks along +y), round towards +x.
  const fwd = [Math.sin(az) * Math.cos(el), -Math.cos(az) * Math.cos(el), Math.sin(el)];
  const right = [Math.cos(az), Math.sin(az), 0];
  const up = [fwd[1] * right[2] - fwd[2] * right[1], fwd[2] * right[0] - fwd[0] * right[2], fwd[0] * right[1] - fwd[1] * right[0]];
  const scale = (0.92 * Math.min(W, H)) / (2 * radius);
  const light = norm([fwd[0] - 0.5 * right[0] + 0.6 * up[0], fwd[1] - 0.5 * right[1] + 0.6 * up[1], fwd[2] - 0.5 * right[2] + 0.6 * up[2]]);
  const depth = new Float32Array(W * H).fill(-Infinity);
  const parts = triangleParts(ix.length / 3, shape.partRuns);
  const colours = shape.colors.map(rgb);
  // The cut: the half nearer the camera goes (the plane through the axis, across the view).
  const cutAway = (i) => view.cut && (p[i] - centre[0]) * fwd[0] + (p[i + 1] - centre[1]) * fwd[1] > 0;
  const sx = new Float32Array(3);
  const sy = new Float32Array(3);
  const sz = new Float32Array(3);
  for (let t = 0; t < ix.length; t += 3) {
    const [a, b, c] = [ix[t] * 3, ix[t + 1] * 3, ix[t + 2] * 3];
    if (cutAway(a) && cutAway(b) && cutAway(c)) continue;
    for (const [k, i] of [[0, a], [1, b], [2, c]]) {
      const d = [p[i] - centre[0], p[i + 1] - centre[1], p[i + 2] - centre[2]];
      sx[k] = W / 2 + scale * (d[0] * right[0] + d[1] * right[1] + d[2] * right[2]);
      sy[k] = H / 2 - scale * (d[0] * up[0] + d[1] * up[1] + d[2] * up[2]);
      sz[k] = d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2];
    }
    // The face's normal, lit on whichever side faces the camera.
    const e1 = [p[b] - p[a], p[b + 1] - p[a + 1], p[b + 2] - p[a + 2]];
    const e2 = [p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2]];
    const n = norm([e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]]);
    const facing = n[0] * fwd[0] + n[1] * fwd[1] + n[2] * fwd[2];
    const s = facing < 0 ? -1 : 1;
    const lit = 0.38 + 0.62 * Math.abs(s * (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]));
    // A wall's inside (seen through the cut) a little darker than its outside.
    const shade = lit * (view.cut && facing < 0 ? 0.82 : 1);
    const part = parts[t / 3];
    const col = part >= 0 ? colours[part % colours.length] || [170, 170, 170] : [150, 150, 150];
    fill(img, w, ox, oy, W, H, depth, sx, sy, sz, [col[0] * shade, col[1] * shade, col[2] * shade]);
  }
  edges(img, w, ox, oy, W, H, depth);
}

function norm(v) {
  const l = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
}

/** One triangle into the image, nearer (larger depth along forward) wins. */
function fill(img, w, ox, oy, W, H, depth, sx, sy, sz, col) {
  const minX = Math.max(0, Math.floor(Math.min(sx[0], sx[1], sx[2])));
  const maxX = Math.min(W - 1, Math.ceil(Math.max(sx[0], sx[1], sx[2])));
  const minY = Math.max(0, Math.floor(Math.min(sy[0], sy[1], sy[2])));
  const maxY = Math.min(H - 1, Math.ceil(Math.max(sy[0], sy[1], sy[2])));
  const area = (sx[1] - sx[0]) * (sy[2] - sy[0]) - (sx[2] - sx[0]) * (sy[1] - sy[0]);
  if (Math.abs(area) < 1e-9) return;
  const [r, g, b] = col.map((v) => Math.max(0, Math.min(255, Math.round(v))));
  for (let y = minY; y <= maxY; y++) {
    const py = y + 0.5;
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5;
      const w0 = ((sx[1] - px) * (sy[2] - py) - (sx[2] - px) * (sy[1] - py)) / area;
      const w1 = ((sx[2] - px) * (sy[0] - py) - (sx[0] - px) * (sy[2] - py)) / area;
      const w2 = 1 - w0 - w1;
      if (w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6) continue;
      // Forward points from the scene to the camera: nearer is larger.
      const z = w0 * sz[0] + w1 * sz[1] + w2 * sz[2];
      const k = y * W + x;
      if (z <= depth[k]) continue;
      depth[k] = z;
      const o = ((oy + y) * w + ox + x) * 3;
      img[o] = r;
      img[o + 1] = g;
      img[o + 2] = b;
    }
  }
}

/** Dark outlines where the depth jumps (the silhouette and folds), for a drawing's clarity. */
function edges(img, w, ox, oy, W, H, depth) {
  let [lo, hi] = [Infinity, -Infinity];
  for (const d of depth) if (Number.isFinite(d)) [lo, hi] = [Math.min(lo, d), Math.max(hi, d)];
  const jump = Math.max(1e-6, (hi - lo) * 0.04);
  for (let y = 1; y < H - 1; y++) {
    for (let x = 1; x < W - 1; x++) {
      const d = depth[y * W + x];
      const n = [depth[y * W + x - 1], depth[y * W + x + 1], depth[(y - 1) * W + x], depth[(y + 1) * W + x]];
      const edge = Number.isFinite(d) ? n.some((m) => !Number.isFinite(m) || Math.abs(m - d) > jump) : false;
      if (!edge) continue;
      const o = ((oy + y) * w + ox + x) * 3;
      img[o] = img[o] * 0.35;
      img[o + 1] = img[o + 1] * 0.35;
      img[o + 2] = img[o + 2] * 0.35;
    }
  }
}

// ---- Labels: a 5 × 7 font (columns, bit 0 at the top), space to Z.

const FONT = [
  0, 0, 0, 0, 0, 0, 0, 95, 0, 0, 0, 7, 0, 7, 0, 20, 127, 20, 127, 20, 36, 42, 127, 42, 18, 35, 19, 8, 100, 98, 54, 73, 85, 34, 80, 0, 5, 3, 0, 0, 0, 28, 34, 65, 0, 0, 65, 34, 28, 0, 8, 42, 28, 42, 8, 8, 8, 62, 8,
  8, 0, 80, 48, 0, 0, 8, 8, 8, 8, 8, 0, 96, 96, 0, 0, 32, 16, 8, 4, 2, 62, 81, 73, 69, 62, 0, 66, 127, 64, 0, 66, 97, 81, 73, 70, 33, 65, 69, 75, 49, 24, 20, 18, 127, 16, 39, 69, 69, 69, 57, 60, 74, 73, 73, 48, 1,
  113, 9, 5, 3, 54, 73, 73, 73, 54, 6, 73, 73, 41, 30, 0, 54, 54, 0, 0, 0, 86, 54, 0, 0, 0, 8, 20, 34, 65, 20, 20, 20, 20, 20, 65, 34, 20, 8, 0, 2, 1, 81, 9, 6, 50, 73, 121, 65, 62, 126, 17, 17, 17, 126, 127, 73,
  73, 73, 54, 62, 65, 65, 65, 34, 127, 65, 65, 34, 28, 127, 73, 73, 73, 65, 127, 9, 9, 1, 1, 62, 65, 65, 81, 50, 127, 8, 8, 8, 127, 0, 65, 127, 65, 0, 32, 64, 65, 63, 1, 127, 8, 20, 34, 65, 127, 64, 64, 64, 64,
  127, 2, 4, 2, 127, 127, 4, 8, 16, 127, 62, 65, 65, 65, 62, 127, 9, 9, 9, 6, 62, 65, 81, 33, 94, 127, 9, 25, 41, 70, 70, 73, 73, 73, 49, 1, 1, 127, 1, 1, 63, 64, 64, 64, 63, 31, 32, 64, 32, 31, 127, 32, 24, 32,
  127, 99, 20, 8, 20, 99, 3, 4, 120, 4, 3, 97, 81, 73, 69, 67,
];

/**
 * Writes text (capitals; other letters become capitals, unknown ones `?`) at (x, y), each dot
 * `size` px, dark grey.
 * @param {Uint8Array} img
 * @param {number} w
 * @param {number} h
 */
export function label(img, w, h, text, x, y, size = 2) {
  let cx = x;
  for (const ch of String(text).toUpperCase()) {
    let code = ch.charCodeAt(0);
    if (code < 32 || code > 90) code = 63;
    for (let col = 0; col < 5; col++) {
      const bits = FONT[(code - 32) * 5 + col];
      for (let row = 0; row < 7; row++) {
        if (!((bits >> row) & 1)) continue;
        for (let dy = 0; dy < size; dy++)
          for (let dx = 0; dx < size; dx++) {
            const [px, py] = [cx + col * size + dx, y + row * size + dy];
            if (px < 0 || py < 0 || px >= w || py >= h) continue;
            const o = (py * w + px) * 3;
            img[o] = img[o + 1] = img[o + 2] = 40;
          }
      }
    }
    cx += 6 * size;
  }
}

/**
 * A sheet: cells in a grid, each a shape from a view with its label above; one scale for all
 * (the largest shape fills its cell), so sizes compare. Returns RGB pixels and the size.
 * @param {{ shape: Shape, view: View, label: string }[]} cells
 * @param {{ columns?: number, cell?: number }} [o]
 */
export function sheet(cells, o = {}) {
  const columns = Math.max(1, Math.min(cells.length, o.columns || Math.ceil(Math.sqrt(cells.length))));
  const rows = Math.ceil(cells.length / columns);
  const cell = Math.max(120, Math.min(800, o.cell || 360));
  const head = 22;
  const [w, h] = [columns * cell, rows * (cell + head)];
  const img = new Uint8Array(w * h * 3).fill(255);
  let frame = 1;
  for (const c of cells) {
    if (!c.shape.positions.length) continue;
    const [lo, hi] = bounds(c.shape.positions);
    frame = Math.max(frame, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2);
  }
  cells.forEach((c, i) => {
    const [x, y] = [(i % columns) * cell, Math.floor(i / columns) * (cell + head)];
    // The shapes keep their own centre; one scale for all.
    draw(img, w, h, c.shape, c.view, { x, y: y + head, w: cell, h: cell, frame });
    label(img, w, h, c.label.slice(0, Math.floor((cell - 8) / 12)), x + 6, y + 4, 2);
    // A hairline between cells.
    for (let k = 0; k < cell; k++) {
      const o = ((y + head + k) * w + x) * 3;
      if (x > 0) img[o] = img[o + 1] = img[o + 2] = 215;
    }
  });
  return { img, w, h };
}

// ---- PNG: RGB, 8 bits, every row unfiltered, compressed with zlib (CompressionStream).

const CRC = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

/** @param {Uint8Array} bytes */
export function crc32(bytes, c = 0xffffffff) {
  for (let i = 0; i < bytes.length; i++) c = CRC[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  return c;
}

/**
 * RGB pixels as a PNG file.
 * @param {Uint8Array} img
 * @param {number} w
 * @param {number} h
 * @returns {Promise<Uint8Array>}
 */
export async function png(img, w, h) {
  const raw = new Uint8Array(h * (w * 3 + 1));
  for (let y = 0; y < h; y++) raw.set(img.subarray(y * w * 3, (y + 1) * w * 3), y * (w * 3 + 1) + 1);
  const zipped = new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate'))).arrayBuffer());
  const chunk = (type, data) => {
    const out = new Uint8Array(12 + data.length);
    const v = new DataView(out.buffer);
    v.setUint32(0, data.length);
    out.set(new TextEncoder().encode(type), 4);
    out.set(data, 8);
    v.setUint32(8 + data.length, (crc32(out.subarray(4, 8 + data.length)) ^ 0xffffffff) >>> 0);
    return out;
  };
  const ihdr = new Uint8Array(13);
  const v = new DataView(ihdr.buffer);
  v.setUint32(0, w);
  v.setUint32(4, h);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const parts = [new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zipped), chunk('IEND', new Uint8Array(0))];
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/** Bytes as base64 (in pieces: one big call overflows the stack). */
export function base64(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
