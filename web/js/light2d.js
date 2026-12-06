// Light in the plan: where the bulb's light goes, as a soft picture of the light in the plan's
// cross-section (the lamp cut through its axis). Light particles leave the frosted glass from all
// over its surface, each spread round its way out (a frosted bulb glows evenly), and are followed
// in 3D: the walls are their profiles turned round the axis (cones' bands, rings, cylinders), so
// a particle can cross the lamp, pass beside the axis, or meet a wall at a slant, as light does.
// At a shade each one goes through (in the wall's colour, by how much the wall lets through) or
// comes back off it (in its colour too, less what a dark colour takes); the plastic's roughness
// spreads both (a printed wall frosts the light). The socket and the bulb's cap take what reaches
// them. The picture is how much light passes through each cell of the cut: the length of path
// through the cell's ring round the axis per the ring's size (a fluence, as a camera would see
// the light in a slightly hazy room), so it falls off with the distance squared as it does, with
// no made-up fall-off. One grid per how many walls the light has met (0: the bulb's direct light;
// 1, 2, 3 or more), blurred a little and made to fit the screen's range (the brightest 1 % white).
// The shares going down, sideways and up are the particles' own (each one a share of the bulb).
//
// Not photometric (walls as thin as their centre line, one albedo for every plastic), but the
// geometry and the fall-off are real.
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
  // The lamp's up, along the axis (the plane's y is the axis: z in 3D).
  const upZ = (scene.up || [0, 1])[1] < 0 ? -1 : 1;
  const geo = buildGeometry(scene.walls || [], scene.blockers || [], new Map(scene.offsets || []));
  const [x0, y0, x1, y1] = scene.box;
  const cells = Math.max(16, Math.min(1200, Math.round(scene.cells || CELLS)));
  const cell = Math.max(x1 - x0, y1 - y0) / cells;
  const nx = Math.max(1, Math.ceil((x1 - x0) / cell));
  const ny = Math.max(1, Math.ceil((y1 - y0) / cell));
  const orders = Array.from({ length: ORDERS }, () => new Float32Array(nx * ny * 3));
  const reach = Math.max(Math.abs(x0), Math.abs(x1));
  const surface = glowSurface(scene.glow || []);
  const step = 0.75 * cell;
  // Each column's ring round the axis, as its size per cell of the cut (π·(rb² − ra²) / cell,
  // which is 2π·r far out): exact down to the axis, so the column on it is lit as the ones
  // beside it (taking each point's own radius made the light there too little or too much).
  const ringSize = new Float64Array(nx);
  for (let i = 0; i < nx; i++) {
    const ra = Math.max(0, x0 + i * cell);
    const rb = Math.max(0, x0 + (i + 1) * cell);
    ringSize[i] = (Math.PI * (rb * rb - ra * ra)) / cell;
  }
  const out = { down: 0, side: 0, up: 0, lost: 0 };
  let total = 0;
  let photons = 0;

  /**
   * The light along a piece of a 3D path into its order's grid, at each point's (radius, height):
   * the length of path through a cell's ring round the axis per the ring's size (π·(rb² − ra²)·cell,
   * about 2π·r·cell²),
   * which is how much light there is there (its fluence), as a camera in a slightly hazy room
   * would see it in the cut.
   */
  const deposit = (o, d, t, rgb, order) => {
    const grid = orders[Math.min(ORDERS - 1, order)];
    const [ta, tb] = clip3(o, d, t, y0, y1, reach);
    if (tb <= ta) return;
    for (let u = ta + step * rnd(); u < tb; u += step) {
      const px = o[0] + d[0] * u;
      const py = o[1] + d[1] * u;
      const r = Math.hypot(px, py);
      const z = o[2] + d[2] * u;
      const i = Math.floor((r - x0) / cell);
      const j = Math.floor((y1 - z) / cell);
      if (i < 0 || j < 0 || i >= nx || j >= ny) continue;
      const k = 3 * (j * nx + i);
      if (!(ringSize[i] > 0)) continue;
      const f = step / ringSize[i];
      grid[k] += rgb[0] * f;
      grid[k + 1] += rgb[1] * f;
      grid[k + 2] += rgb[2] * f;
    }
  };

  const one = () => {
    // From anywhere on the glass (by area: a ring's length times how far round it is), any way
    // round the axis, out as a frosted glass sends it (the cosine law).
    const e = surface.pick(rnd());
    const f = rnd();
    const r0 = e.a[0] + (e.b[0] - e.a[0]) * f;
    const phi = 2 * Math.PI * rnd();
    const [c, sn] = [Math.cos(phi), Math.sin(phi)];
    let o = [r0 * c, r0 * sn, e.a[1] + (e.b[1] - e.a[1]) * f];
    let d = lambert3([e.n[0] * c, e.n[0] * sn, e.n[1]], rnd);
    total++;
    photons++;
    let rgb = colour.slice();
    let order = 0;
    let skip = -1;
    let skipT = 0;
    for (;;) {
      const hit = nearest(geo, o, d, skip, skipT);
      if (!hit) {
        deposit(o, d, Infinity, rgb, order);
        const along = d[2] * upZ;
        const share = luminance(rgb) / (luminance(colour) || 1);
        if (along > 0.5) out.up += share;
        else if (along < -0.5) out.down += share;
        else out.side += share;
        return;
      }
      deposit(o, d, hit.t, rgb, order);
      if (hit.owner < 0 || order >= DEPTH) return;
      const wall = geo.walls[hit.owner];
      const op = Math.min(1, Math.max(0, wall.opacity));
      const rough = Math.min(1, Math.max(0, wall.rough ?? 0.5));
      const through = rnd() >= op;
      // Its colour (and, back off it, what a dark colour takes); then kept or not by how bright it
      // still is, so each particle keeps the bulb's brightness and only its colour changes.
      const keep = through ? 1 : ALBEDO;
      rgb = rgb.map((v, k) => v * wall.rgb[k] * keep);
      const bright = Math.max(...rgb);
      if (bright <= 0 || rnd() >= bright) return;
      rgb = rgb.map((v) => v / bright);
      o = [o[0] + d[0] * hit.t, o[1] + d[1] * hit.t, o[2] + d[2] * hit.t];
      // The side it leaves on: past the wall, or back where it came from.
      const n = through ? hit.n.map((v) => -v) : hit.n;
      const dn = dot(d, hit.n);
      const smooth = through ? d : d.map((v, k) => v - 2 * dn * hit.n[k]);
      // Spread by the plastic: scattered all round (a printed wall frosts the light), or near its way.
      d = rnd() < 0.3 + 0.65 * rough ? lambert3(n, rnd) : turn3(smooth, n, (0.04 + 0.35 * rough) * gauss(rnd), rnd);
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

/** The glass's surface: its edges (one side), each with its outward normal; `pick` by area. */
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
  // By area: each edge is a ring round the axis, its length times how far round it goes.
  const cum = [];
  let acc = 0;
  for (const e of edges) cum.push((acc += e.len * Math.max(1e-3, (Math.abs(e.a[0]) + Math.abs(e.b[0])) / 2)));
  return {
    length: edges.length,
    /** The edge at `u` (0..1) of the way round by area. */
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

function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

/** Two unit vectors square to `n` and to each other. */
function frame(n) {
  const a = Math.abs(n[0]) < 0.9 ? [1, 0, 0] : [0, 1, 0];
  let u = [n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0]];
  const l = Math.hypot(...u) || 1;
  u = u.map((v) => v / l);
  const v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
  return [u, v];
}

/** A way out round a normal, as a matte surface sends light (the cosine law). */
function lambert3(n, rnd) {
  const [u, v] = frame(n);
  const a = 2 * Math.PI * rnd();
  const q = rnd();
  const s = Math.sqrt(q);
  const c = Math.sqrt(1 - q);
  return [0, 1, 2].map((k) => n[k] * c + s * (u[k] * Math.cos(a) + v[k] * Math.sin(a)));
}

/** A way turned by `a` (radians) about a random axis square to it, kept on the side of `n`. */
function turn3(d, n, a, rnd) {
  const [u, v] = frame(d);
  const b = 2 * Math.PI * rnd();
  const c = Math.cos(a);
  const s = Math.sin(a);
  const r = [0, 1, 2].map((k) => d[k] * c + s * (u[k] * Math.cos(b) + v[k] * Math.sin(b)));
  return dot(r, n) > 0.02 ? r : d;
}

/** A normally distributed number (Box–Muller). */
function gauss(rnd) {
  return Math.sqrt(-2 * Math.log(1 - rnd())) * Math.cos(2 * Math.PI * rnd());
}

/**
 * The part [from, to] of a 3D ray's first `t` within the picture: between heights `z0` and `z1`
 * and no further than `reach` from the axis (from ≥ to: none of it).
 */
function clip3(o, d, t, z0, z1, reach) {
  let a = 0;
  let b = t;
  if (Math.abs(d[2]) < 1e-12) {
    if (o[2] < z0 || o[2] > z1) return [1, 0];
  } else {
    let p = (z0 - o[2]) / d[2];
    let q = (z1 - o[2]) / d[2];
    if (p > q) [p, q] = [q, p];
    a = Math.max(a, p);
    b = Math.min(b, q);
  }
  // Within the cylinder of radius `reach`: (o + d·t)_xy² ≤ reach².
  const A = d[0] * d[0] + d[1] * d[1];
  if (A < 1e-12) return o[0] * o[0] + o[1] * o[1] <= reach * reach ? [a, b] : [1, 0];
  const B = o[0] * d[0] + o[1] * d[1];
  const C = o[0] * o[0] + o[1] * o[1] - reach * reach;
  const disc = B * B - A * C;
  if (disc < 0) return [1, 0];
  const sq = Math.sqrt(disc);
  return [Math.max(a, (-B - sq) / A), Math.min(b, (-B + sq) / A)];
}

/**
 * The walls and blockers as pieces of a profile round the axis (radius, height: each turned
 * round the axis is a cone's band, a ring or a cylinder), in chunks (each with its box): a part's
 * points as given (one side), a jump between pieces of a part (longer than a wall's pieces) left
 * out; a blocker's outline (both sides of the axis) by its distance from the axis.
 * @param {Wall[]} walls
 * @param {number[][][]} blockers
 * @param {Map<string, number>} offsets
 */
function buildGeometry(walls, blockers, offsets) {
  /** @type {{ ra: number, za: number, rb: number, zb: number, owner: number }[]} */
  const segs = [];
  const add = (ra, za, rb, zb, owner) => {
    // A piece across the axis: the two halves (each turned round is the same disc).
    if ((ra < 0 && rb > 0) || (ra > 0 && rb < 0)) {
      const f = ra / (ra - rb);
      const zm = za + (zb - za) * f;
      add(ra, za, 0, zm, owner);
      add(0, zm, rb, zb, owner);
      return;
    }
    segs.push({ ra: Math.abs(ra), za, rb: Math.abs(rb), zb, owner });
  };
  walls.forEach((wall, owner) => {
    const pts = thin(wall.points, 1500);
    const dz = offsets.get(wall.part) || 0;
    const jump = Math.max(10, 8 * wall.width);
    for (let i = 1; i < pts.length; i++) {
      const [r0, z0] = pts[i - 1];
      const [r1, z1] = pts[i];
      if (Math.hypot(r1 - r0, z1 - z0) > jump) continue;
      add(Math.abs(r0), z0 + dz, Math.abs(r1), z1 + dz, owner);
    }
  });
  for (const outline of blockers) {
    for (let i = 0; i < outline.length; i++) {
      const [ax, ay] = outline[i];
      const [bx, by] = outline[(i + 1) % outline.length];
      add(ax, ay, bx, by, -1);
    }
  }
  const chunks = [];
  for (let i = 0; i < segs.length; i += CHUNK) {
    const list = segs.slice(i, i + CHUNK);
    let [r0, z0, r1, z1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const s of list) {
      r0 = Math.min(r0, s.ra, s.rb);
      z0 = Math.min(z0, s.za, s.zb);
      r1 = Math.max(r1, s.ra, s.rb);
      z1 = Math.max(z1, s.za, s.zb);
    }
    chunks.push({ list, box: [r0, z0, r1, z1] });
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
 * The nearest hit along a 3D ray: its distance, which wall (or -1: a blocker) and the surface's
 * normal facing the ray. Hits on `skip` nearer than `skipT` don't count (the wall just passed).
 */
function nearest(geo, o, d, skip, skipT) {
  let best = Infinity;
  let hit = null;
  // The ray's distance from the axis squared, ρ²(t) = A t² + 2B t + C.
  const A = d[0] * d[0] + d[1] * d[1];
  const B = o[0] * d[0] + o[1] * d[1];
  const C = o[0] * o[0] + o[1] * o[1];
  for (const { list, box } of geo.chunks) {
    if (!bandHit(box, o, d, A, B, C, best)) continue;
    for (const s of list) {
      const t = crossing(s, o, d, A, B, C);
      if (!(t > 1e-4) || t >= best) continue;
      if (s.owner === skip && t < skipT) continue;
      best = t;
      hit = { t, s };
    }
  }
  if (!hit) return null;
  // The normal: the profile piece's, square to it in the (radius, height) plane, turned round to
  // where it's hit.
  const { s, t } = hit;
  const er = s.rb - s.ra;
  const ez = s.zb - s.za;
  const len = Math.hypot(er, ez) || 1;
  const hx = o[0] + d[0] * t;
  const hy = o[1] + d[1] * t;
  const rh = Math.hypot(hx, hy);
  const [ux, uy] = rh > 1e-9 ? [hx / rh, hy / rh] : [1, 0];
  let n = [(ez / len) * ux, (ez / len) * uy, -er / len];
  if (dot(n, d) > 0) n = n.map((v) => -v);
  return { t: hit.t, owner: s.owner, n };
}

/**
 * Where a ray first meets a profile piece turned round the axis (a cone's band, a ring or a
 * cylinder): the nearest t > 0, or Infinity.
 */
function crossing(s, o, d, A, B, C) {
  const dz = s.zb - s.za;
  const dr = s.rb - s.ra;
  if (Math.abs(dz) < 1e-9) {
    // A flat ring: the plane at its height, within its radii.
    if (Math.abs(d[2]) < 1e-12) return Infinity;
    const t = (s.za - o[2]) / d[2];
    if (!(t > 1e-4)) return Infinity;
    const r2 = A * t * t + 2 * B * t + C;
    const lo = Math.min(s.ra, s.rb);
    const hi = Math.max(s.ra, s.rb);
    return r2 >= lo * lo && r2 <= hi * hi ? t : Infinity;
  }
  // Its radius along the height, ρ = c0 + c1·t on the ray: ρ²(t) = (c0 + c1 t)², ρ ≥ 0, within
  // the piece's heights.
  const k = dr / dz;
  const c0 = s.ra + k * (o[2] - s.za);
  const c1 = k * d[2];
  const qa = A - c1 * c1;
  const qb = 2 * (B - c0 * c1);
  const qc = C - c0 * c0;
  let roots;
  if (Math.abs(qa) < 1e-12) {
    if (Math.abs(qb) < 1e-12) return Infinity;
    roots = [-qc / qb];
  } else {
    const disc = qb * qb - 4 * qa * qc;
    if (disc < 0) return Infinity;
    const sq = Math.sqrt(disc);
    const r1 = (-qb - sq) / (2 * qa);
    const r2 = (-qb + sq) / (2 * qa);
    roots = r1 < r2 ? [r1, r2] : [r2, r1];
  }
  for (const t of roots) {
    if (!(t > 1e-4)) continue;
    const u = (o[2] + d[2] * t - s.za) / dz;
    if (u < 0 || u > 1 || c0 + c1 * t < -1e-9) continue;
    return t;
  }
  return Infinity;
}

/**
 * Whether a ray may meet a chunk (its [r0, z0, r1, z1] in the (radius, height) plane) nearer than
 * `tmax`: within its heights over some stretch of t, and within its radii somewhere on that
 * stretch.
 */
function bandHit(box, o, d, A, B, C, tmax) {
  let t0 = 0;
  let t1 = tmax;
  if (Math.abs(d[2]) < 1e-12) {
    if (o[2] < box[1] - 1e-9 || o[2] > box[3] + 1e-9) return false;
  } else {
    let a = (box[1] - o[2]) / d[2];
    let b = (box[3] - o[2]) / d[2];
    if (a > b) [a, b] = [b, a];
    t0 = Math.max(t0, a - 1e-6);
    t1 = Math.min(t1, b + 1e-6);
    if (t0 > t1) return false;
  }
  // ρ² over [t0, t1]: its least (at the ray's nearest to the axis, if within) and its most.
  const at = (t) => A * t * t + 2 * B * t + C;
  const hi = Number.isFinite(t1) ? Math.max(at(t0), at(t1)) : Infinity;
  const tm = A > 1e-12 ? -B / A : t0;
  const lo = tm > t0 && tm < t1 ? at(tm) : Math.min(at(t0), Number.isFinite(t1) ? at(t1) : Infinity);
  const r0 = box[0] - 1e-6;
  const r1 = box[2] + 1e-6;
  return hi >= Math.max(0, r0) ** 2 * Math.sign(r0) && lo <= r1 * r1;
}
