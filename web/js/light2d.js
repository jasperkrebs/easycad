// Light in the plan: where the bulb's light goes, as a soft picture of the light in the plan's
// cross-section (the lamp cut through its axis). Many light particles leave the frosted glass,
// from all over its surface, each spread round its way out (a frosted bulb glows evenly). At a
// shade each one goes through (in the wall's colour, by how much the wall lets through) or comes
// back off it (in its colour too, less what a dark colour takes); the plastic's roughness spreads
// both (a printed wall frosts the light). The socket and the bulb's cap take what reaches them.
// The light's path is added into a grid of cells, one grid per how many walls the light has met
// (0: the bulb's direct light; 1, 2, 3 or more), which is what the picture shows, blurred a
// little and made to fit the screen's range (the brightest few percent white).
//
// It's a sketch, not a photometric model: two dimensions (the section; light thins out with the
// distance it has come, as in a room, by an extra fall-off), walls as thin as their centre line.
// The share going down, sideways and up counts each particle by the ring round the axis it stands
// for (a particle along the axis stands for little of the bulb's light).
//
// Pure (no DOM), so the node tests can check it; the plan runs it in a worker
// (`light.worker.js`), a batch at a time. Lengths in mm, colours as RGB 0..1.

/** Segments a chunk holds: each chunk's box is tested before its segments. */
const CHUNK = 24;
/** A wall's reflectance at its most (white plastic: about 85 %). */
const ALBEDO = 0.85;
/** Walls a particle is followed through at most. */
const DEPTH = 12;
/** The grid's cells along its longer side. */
const CELLS = 360;
/** Light whose order is this or more is counted together (the "3+" chip). */
export const ORDERS = 4;

/**
 * @typedef {{ part: string, points: number[][], width: number, rgb: number[], opacity: number, rough?: number }} Wall
 *   a part: its (radius, z) points in order as the plan draws it (one side: it's mirrored), its
 *   bead width, its colour, how solid it is (1: lets nothing through) and how rough its plastic is
 *   (0 glossy to 1 matte: how much it spreads the light)
 * @typedef {{
 *   walls: Wall[],
 *   blockers?: number[][][],
 *   glow: number[][],
 *   light?: number[],
 *   up?: number[],
 *   box: number[],
 *   cells?: number,
 *   offsets?: [string, number][],
 *   seed?: number,
 * }} LightScene
 *   `blockers`: closed outlines that take the light (socket, cap); `glow`: the bulb's glass, one
 *   side of the axis (its profile, from the cap to the tip; mirrored); `light`: its colour; `up`:
 *   the lamp's up in the plane; `box`: the grid's [x0, y0, x1, y1] (x across the axis, y the
 *   recipe's z); `offsets`: a part's shift in z (taken apart)
 * @typedef {{
 *   nx: number, ny: number, box: number[], orders: Float32Array[], photons: number,
 *   out: { down: number, side: number, up: number, lost: number },
 * }} LightResult
 *   the grids (RGB per cell, row by row from the box's top) per order, the particles sent so far
 */

/** Luminance (Rec. 709) of linear RGB. */
export function luminance(rgb) {
  return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
}

/** A '#rrggbb' colour as RGB 0..1 (grey for anything else). */
export function rgbOf(hex) {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(String(hex));
  return m ? [1, 2, 3].map((i) => parseInt(m[i], 16) / 255) : [0.5, 0.5, 0.5];
}

/** A small seeded random number generator (mulberry32): the same scene, the same picture. */
function random(seed) {
  let a = seed >>> 0 || 1;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * The light in a scene, sent a batch at a time: `run(n)` sends n more particles, `result()` is the
 * picture so far.
 * @param {LightScene} scene
 */
export function makeLight(scene) {
  const rnd = random(scene.seed ?? 1);
  const light = scene.light || [1, 1, 1];
  const top = Math.max(...light) || 1;
  const colour = light.map((c) => c / top);
  const up = scene.up || [0, 1];
  const geo = buildGeometry(scene.walls || [], scene.blockers || [], new Map(scene.offsets || []));
  const [x0, y0, x1, y1] = scene.box;
  const cells = Math.max(16, Math.min(1200, Math.round(scene.cells || CELLS)));
  const cell = Math.max(x1 - x0, y1 - y0) / cells;
  const nx = Math.max(1, Math.ceil((x1 - x0) / cell));
  const ny = Math.max(1, Math.ceil((y1 - y0) / cell));
  const orders = Array.from({ length: ORDERS }, () => new Float32Array(nx * ny * 3));
  // The light thins out with the way it has come (in the section it would only spread one way;
  // round the axis it spreads the other way too): half by a twelfth of the box's size.
  const fall = Math.max(10, Math.max(x1 - x0, y1 - y0) / 12);
  const surface = glowSurface(scene.glow || []);
  const step = 0.75 * cell;
  const out = { down: 0, side: 0, up: 0, lost: 0 };
  let total = 0;
  let photons = 0;

  /** The light along a piece of a path into its order's grid; `s` is the way come before it. */
  const deposit = (o, d, t, rgb, order, s) => {
    const grid = orders[Math.min(ORDERS - 1, order)];
    // Only the part of the piece inside the box.
    const [ta, tb] = clip(o, d, t, scene.box);
    if (tb <= ta) return;
    for (let u = ta + step * rnd(); u < tb; u += step) {
      const px = o[0] + d[0] * u;
      const py = o[1] + d[1] * u;
      const i = Math.floor((px - x0) / cell);
      const j = Math.floor((y1 - py) / cell);
      if (i < 0 || j < 0 || i >= nx || j >= ny) continue;
      const k = 3 * (j * nx + i);
      const f = (step * fall) / (fall + s + u);
      grid[k] += rgb[0] * f;
      grid[k + 1] += rgb[1] * f;
      grid[k + 2] += rgb[2] * f;
    }
  };

  const one = () => {
    // From anywhere on the glass (by length), either side of the axis, spread round its normal.
    const e = surface.pick(rnd());
    const side = rnd() < 0.5 ? 1 : -1;
    const f = rnd();
    let o = [side * (e.a[0] + (e.b[0] - e.a[0]) * f), e.a[1] + (e.b[1] - e.a[1]) * f];
    let d = lambert([side * e.n[0], e.n[1]], rnd);
    const w = ring(d, up);
    total += w;
    photons++;
    let rgb = colour.slice();
    let order = 0;
    let s = 0;
    let skip = -1;
    let skipT = 0;
    for (;;) {
      const hit = nearest(geo, o, d, skip, skipT);
      if (!hit) {
        deposit(o, d, Infinity, rgb, order, s);
        const along = d[0] * up[0] + d[1] * up[1];
        const share = (w * luminance(rgb)) / (luminance(colour) || 1);
        if (along > 0.5) out.up += share;
        else if (along < -0.5) out.down += share;
        else out.side += share;
        return;
      }
      deposit(o, d, hit.t, rgb, order, s);
      s += hit.t;
      if (hit.owner < 0 || order >= DEPTH) return;
      const wall = geo.walls[hit.owner];
      const op = Math.min(1, Math.max(0, wall.opacity));
      const rough = Math.min(1, Math.max(0, wall.rough ?? 0.5));
      const through = rnd() >= op;
      // Its colour (and, back off it, what a dark colour takes); then kept or not by how bright it
      // still is, so each particle keeps the bulb's brightness and only its colour changes.
      const keep = through ? 1 : ALBEDO;
      rgb = rgb.map((c, k) => c * wall.rgb[k] * keep);
      const bright = Math.max(...rgb);
      if (bright <= 0 || rnd() >= bright) return;
      rgb = rgb.map((c) => c / bright);
      o = [o[0] + d[0] * hit.t, o[1] + d[1] * hit.t];
      // The side it leaves on: past the wall, or back where it came from.
      const n = through ? [-hit.n[0], -hit.n[1]] : hit.n;
      const dn = d[0] * hit.n[0] + d[1] * hit.n[1];
      const smooth = through ? d : [d[0] - 2 * dn * hit.n[0], d[1] - 2 * dn * hit.n[1]];
      // Spread by the plastic: scattered all round (a printed wall frosts the light), or near its way.
      d = rnd() < 0.3 + 0.65 * rough ? lambert(n, rnd) : turn(smooth, n, (0.04 + 0.35 * rough) * gauss(rnd));
      order++;
      skip = hit.owner;
      skipT = 2.5 * wall.width + 0.5;
    }
  };

  return {
    /** Sends `n` more particles. */
    run(n) {
      if (!surface.length) return;
      for (let i = 0; i < n; i++) one();
    },
    /** @returns {LightResult} */
    result() {
      const f = total > 0 ? 1 / total : 0;
      const shares = { down: out.down * f, side: out.side * f, up: out.up * f, lost: 0 };
      shares.lost = Math.max(0, 1 - shares.down - shares.side - shares.up);
      return { nx, ny, box: [x0, y1 - ny * cell, x0 + nx * cell, y1], orders, photons, out: shares };
    },
  };
}

/** The light in a scene, all at once (`photons` particles). */
export function simulateLight(scene, photons = 20000) {
  const sim = makeLight(scene);
  sim.run(photons);
  return sim.result();
}

/**
 * The picture of the light: the orders asked for, added up, mirrored (the lamp is round, so both
 * halves are the same light), blurred a little and brought into the screen's range over a dark
 * ground (`exposure`: what's white; `exposureOf` gives one), fading out at the box's edges.
 * @param {LightResult} res
 * @param {number[]} shown orders (0..3)
 * @param {number} exposure
 * @param {number[]} [ground] the dark ground, sRGB 0..255
 * @returns {{ width: number, height: number, data: Uint8ClampedArray }} RGBA, row by row
 */
export function lightPicture(res, shown, exposure, ground = [6, 7, 10]) {
  const { nx, ny } = res;
  const sum = summed(res, shown);
  const data = new Uint8ClampedArray(nx * ny * 4);
  const edge = Math.max(2, Math.round(0.2 * Math.min(nx, ny)));
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i < nx; i++) {
      const k = j * nx + i;
      // Fading out over the last of the box, so its edge doesn't show.
      const near = Math.min(i, j, nx - 1 - i, ny - 1 - j);
      const t = Math.min(1, near / edge);
      const fade = t * t * (3 - 2 * t);
      for (let c = 0; c < 3; c++) {
        // Soft on the bright end (film-like), then the screen's gamma.
        const v = 1 - Math.exp(-sum[3 * k + c] * exposure);
        const lit = 255 * Math.min(1, v * fade) ** (1 / 2.2);
        data[4 * k + c] = ground[c] + ((255 - ground[c]) * lit) / 255;
      }
      data[4 * k + 3] = 255;
    }
  }
  return { width: nx, height: ny, data };
}

/** An exposure for the picture: all the light, its brightest 1 % of the lit cells near white. */
export function exposureOf(res) {
  const sum = summed(res, [0, 1, 2, 3]);
  const lum = [];
  for (let k = 0; k < sum.length; k += 3) {
    const l = luminance([sum[k], sum[k + 1], sum[k + 2]]);
    if (l > 0) lum.push(l);
  }
  if (!lum.length) return 1;
  lum.sort((a, b) => a - b);
  const white = lum[Math.floor(0.99 * (lum.length - 1))];
  return white > 0 ? 1.2 / white : 1;
}

/** The orders asked for, added up, mirrored across the axis and blurred (RGB per cell, per particle). */
function summed(res, shown) {
  const { nx, ny, box } = res;
  const sum = new Float32Array(nx * ny * 3);
  for (const o of new Set(shown.map((v) => Math.min(ORDERS - 1, Math.max(0, v))))) {
    const g = res.orders[o];
    for (let k = 0; k < sum.length; k++) sum[k] += g[k];
  }
  // Mirrored: the cell at -x has the same light as the one at x.
  const cell = (box[2] - box[0]) / nx;
  const mirror = (i) => Math.floor((-(box[0] + (i + 0.5) * cell) - box[0]) / cell);
  const both = new Float32Array(sum.length);
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i < nx; i++) {
      const m = mirror(i);
      for (let c = 0; c < 3; c++) {
        const a = sum[3 * (j * nx + i) + c];
        both[3 * (j * nx + i) + c] = m >= 0 && m < nx ? (a + sum[3 * (j * nx + m) + c]) / 2 : a;
      }
    }
  }
  // Blurred: a box blur twice each way (near a Gaussian), a few cells across.
  const r = 2;
  const tmp = new Float32Array(both.length);
  for (let pass = 0; pass < 2; pass++) {
    blur(both, tmp, nx, ny, r, 1, nx);
    blur(tmp, both, ny, nx, r, nx, 1);
  }
  const scale = res.photons > 0 ? 1 / res.photons : 0;
  for (let k = 0; k < both.length; k++) both[k] *= scale;
  return both;
}

/**
 * A box blur along one way of the grid: `n` cells along it (`step` apart), `m` lines of them
 * (`line` apart), RGB.
 */
function blur(src, dst, n, m, r, step, line) {
  for (let l = 0; l < m; l++) {
    for (let c = 0; c < 3; c++) {
      const at = (i) => src[3 * (l * line + Math.min(n - 1, Math.max(0, i)) * step) + c];
      let acc = 0;
      for (let i = -r; i <= r; i++) acc += at(i);
      for (let i = 0; i < n; i++) {
        dst[3 * (l * line + i * step) + c] = acc / (2 * r + 1);
        acc += at(i + r + 1) - at(i - r);
      }
    }
  }
}

/** The glass's surface: its edges (one side), each with its outward normal; `pick` by length. */
function glowSurface(glow) {
  const poly = [...glow, ...glow.map(([x, y]) => [-x, y]).reverse()];
  /** @type {{ a: number[], b: number[], n: number[], len: number }[]} */
  const edges = [];
  for (let i = 1; i < glow.length; i++) {
    const a = glow[i - 1];
    const b = glow[i];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (len < 1e-6) continue;
    let n = [(b[1] - a[1]) / len, -(b[0] - a[0]) / len];
    const mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    // Outward: just past it is outside the glass.
    if (inside(poly, [mid[0] + n[0] * 0.01 * len, mid[1] + n[1] * 0.01 * len])) n = [-n[0], -n[1]];
    edges.push({ a, b, n, len });
  }
  const cum = [];
  let acc = 0;
  for (const e of edges) cum.push((acc += e.len));
  return {
    length: edges.length,
    /** The edge at `u` (0..1) of the way round by length. */
    pick(u) {
      const want = u * acc;
      let lo = 0;
      let hi = cum.length - 1;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (cum[mid] < want) lo = mid + 1;
        else hi = mid;
      }
      return edges[lo];
    },
  };
}

/** Whether a point is inside a closed outline (even-odd). */
function inside(poly, p) {
  let ins = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > p[1] !== yj > p[1] && p[0] < ((xj - xi) * (p[1] - yi)) / (yj - yi) + xi) ins = !ins;
  }
  return ins;
}

/** A way out round a normal, as a matte surface sends light (the cosine law, in the plane). */
function lambert(n, rnd) {
  const s = 2 * rnd() - 1;
  const c = Math.sqrt(1 - s * s);
  return [n[0] * c - n[1] * s, n[1] * c + n[0] * s];
}

/** A way turned by `a` (radians), kept on the side of `n`. */
function turn(d, n, a) {
  const c = Math.cos(a);
  const s = Math.sin(a);
  const r = [d[0] * c - d[1] * s, d[1] * c + d[0] * s];
  return r[0] * n[0] + r[1] * n[1] > 0.02 ? r : d;
}

/** A normally distributed number (Box–Muller). */
function gauss(rnd) {
  return Math.sqrt(-2 * Math.log(1 - rnd())) * Math.cos(2 * Math.PI * rnd());
}

/** The ring round the axis a way stands for: as wide as it is far from the axis's way. */
function ring(d, up) {
  return Math.abs(d[0] * up[1] - d[1] * up[0]);
}

/** The part [from, to] of a ray's first `t` inside a box (from ≥ to: none of it). */
function clip(o, d, t, box) {
  let a = 0;
  let b = t;
  for (let k = 0; k < 2; k++) {
    if (Math.abs(d[k]) < 1e-12) {
      if (o[k] < box[k] || o[k] > box[k + 2]) return [1, 0];
      continue;
    }
    let p = (box[k] - o[k]) / d[k];
    let q = (box[k + 2] - o[k]) / d[k];
    if (p > q) [p, q] = [q, p];
    a = Math.max(a, p);
    b = Math.min(b, q);
  }
  return [a, b];
}

/**
 * The walls and blockers as segments in chunks (each with its box): a part's points mirrored to
 * both sides of the axis, a jump between pieces of a part (longer than a wall's pieces) left out.
 * @param {Wall[]} walls
 * @param {number[][][]} blockers
 * @param {Map<string, number>} offsets
 */
function buildGeometry(walls, blockers, offsets) {
  /** @type {{ ax: number, ay: number, bx: number, by: number, owner: number }[]} */
  const segs = [];
  walls.forEach((wall, owner) => {
    const pts = thin(wall.points, 1500);
    const dz = offsets.get(wall.part) || 0;
    const jump = Math.max(10, 8 * wall.width);
    for (const side of [1, -1]) {
      for (let i = 1; i < pts.length; i++) {
        const [r0, z0] = pts[i - 1];
        const [r1, z1] = pts[i];
        if (Math.hypot(r1 - r0, z1 - z0) > jump) continue;
        segs.push({ ax: side * r0, ay: z0 + dz, bx: side * r1, by: z1 + dz, owner });
      }
    }
  });
  for (const outline of blockers) {
    for (let i = 0; i < outline.length; i++) {
      const [ax, ay] = outline[i];
      const [bx, by] = outline[(i + 1) % outline.length];
      segs.push({ ax, ay, bx, by, owner: -1 });
    }
  }
  const chunks = [];
  for (let i = 0; i < segs.length; i += CHUNK) {
    const list = segs.slice(i, i + CHUNK);
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const s of list) {
      x0 = Math.min(x0, s.ax, s.bx);
      y0 = Math.min(y0, s.ay, s.by);
      x1 = Math.max(x1, s.ax, s.bx);
      y1 = Math.max(y1, s.ay, s.by);
    }
    chunks.push({ list, box: [x0, y0, x1, y1] });
  }
  return { chunks, walls };
}

/** At most `n` of the points, evenly (the first and last kept). */
function thin(points, n) {
  if (points.length <= n) return points;
  const out = [];
  for (let i = 0; i < n; i++) out.push(points[Math.round((i * (points.length - 1)) / (n - 1))]);
  return out;
}

/**
 * The nearest hit along a ray: its distance, which wall (or -1: a blocker) and the segment's
 * normal facing the ray. Hits on `skip` nearer than `skipT` don't count (the wall just passed).
 */
function nearest(geo, o, d, skip, skipT) {
  let best = Infinity;
  let hit = null;
  const inv = [1 / d[0], 1 / d[1]];
  for (const { list, box } of geo.chunks) {
    if (!boxHit(box, o, inv, best)) continue;
    for (const s of list) {
      const ex = s.bx - s.ax;
      const ey = s.by - s.ay;
      const den = d[0] * ey - d[1] * ex;
      if (Math.abs(den) < 1e-12) continue;
      const wx = s.ax - o[0];
      const wy = s.ay - o[1];
      const t = (wx * ey - wy * ex) / den;
      const u = (wx * d[1] - wy * d[0]) / den;
      if (t < 1e-4 || t >= best || u < 0 || u > 1) continue;
      if (s.owner === skip && t < skipT) continue;
      best = t;
      const len = Math.hypot(ex, ey) || 1;
      let n = [-ey / len, ex / len];
      if (n[0] * d[0] + n[1] * d[1] > 0) n = [-n[0], -n[1]];
      hit = { t, owner: s.owner, n };
    }
  }
  return hit;
}

/** Whether a ray (origin, 1/direction) meets a box nearer than `tmax` (the slab test). */
function boxHit(box, o, inv, tmax) {
  let t0 = 0;
  let t1 = tmax;
  for (let k = 0; k < 2; k++) {
    let a = (box[k] - o[k]) * inv[k];
    let b = (box[k + 2] - o[k]) * inv[k];
    if (Number.isNaN(a) || Number.isNaN(b)) {
      // Parallel to the slab: inside it or not at all.
      if (o[k] < box[k] || o[k] > box[k + 2]) return false;
      continue;
    }
    if (a > b) [a, b] = [b, a];
    t0 = Math.max(t0, a);
    t1 = Math.min(t1, b);
    if (t0 > t1) return false;
  }
  return true;
}
