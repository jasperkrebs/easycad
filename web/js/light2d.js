// Light in the plan: a simple ray tracer in the plan's cross-section (the lamp cut through its
// axis), to see while sketching where the bulb's light goes. Rays leave the bulb's glass; at a
// shade each ray splits: what the wall lets through goes on (straight on, in the wall's colour),
// what it doesn't comes back off it (mirrored, in its colour too), and a dark wall eats the rest.
// The socket and the bulb's cap take what reaches them. Each piece of a ray knows how many walls
// it has met (its order: 0 is the bulb's direct light) and whether it has bounced.
//
// It's a sketch, not a photometric model: two dimensions (the section), mirror bounces (a printed
// wall scatters them), walls as thin as their centre line (a wall is met once, however thick).
// The share of the light going down, sideways and up counts each ray by the ring it stands for
// round the axis (the section's rays near the axis stand for little of the bulb's light).
//
// Pure (no DOM), so the node tests can check it. Lengths in mm, colours as RGB 0..1.

/** Segments a chunk holds: each chunk's box is tested before its segments. */
const CHUNK = 24;
/** Rays dimmer than this (of the bulb's light) aren't followed. */
const DIMMEST = 0.02;
/** A wall's reflectance at its most (white plastic: about 85 %). */
const ALBEDO = 0.85;

/**
 * @typedef {{ part: string, points: number[][], width: number, rgb: number[], opacity: number }} Wall
 *   a part: its (radius, z) points in order as the plan draws it (one side: it's mirrored), its
 *   bead width, its colour and how solid it is (1: lets nothing through)
 * @typedef {{
 *   x1: number, y1: number, x2: number, y2: number, rgb: number[], energy: number,
 *   order: number, bounced: boolean, escaped: boolean,
 * }} RaySegment
 *   a piece of a ray in the plane (x: across the axis, y: the recipe's z): its colour as the light
 *   is now (the brightest channel 1), how much of the light it still carries (0..1), the walls met
 *   before it, whether it has bounced off one, whether it leaves the lamp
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

/**
 * Traces the bulb's light through the walls.
 * @param {{
 *   walls: Wall[],
 *   blockers?: number[][][],
 *   glass?: number[][] | null,
 *   emitters: number[][],
 *   light?: number[],
 *   up?: number[],
 *   rays?: number,
 *   depth?: number,
 *   reach?: number,
 *   offsets?: Map<string, number>,
 * }} scene `blockers`: closed outlines that take the light (socket, cap); `glass`: the bulb's
 *   outline (rays start where they leave it); `emitters`: where its light comes from; `light`: its
 *   colour; `up`: the lamp's up in the plane; `rays`: how many leave the bulb; `depth`: walls a
 *   ray is followed through at most; `reach`: how far a ray that leaves the lamp is drawn;
 *   `offsets`: a part's shift in z (taken apart)
 * @returns {{ segments: RaySegment[], out: { down: number, side: number, up: number, lost: number } }}
 */
export function traceLight(scene) {
  const light = scene.light || [1, 1, 1];
  const lum0 = luminance(light) || 1;
  const up = scene.up || [0, 1];
  const depth = Math.max(0, Math.min(8, scene.depth ?? 4));
  const reach = scene.reach ?? 2000;
  const geo = buildGeometry(scene.walls || [], scene.blockers || [], scene.offsets || new Map());
  const glass = scene.glass && scene.glass.length > 2 ? scene.glass : null;
  const emitters = scene.emitters?.length ? scene.emitters : [[0, 0]];
  const perEmitter = Math.max(8, Math.round((scene.rays ?? 240) / emitters.length));

  /** @type {RaySegment[]} */
  const segments = [];
  const out = { down: 0, side: 0, up: 0, lost: 0 };
  let total = 0;
  /** @type {{ o: number[], d: number[], rgb: number[], order: number, bounced: boolean, skip: number, skipT: number, w: number }[]} */
  const queue = [];
  for (const e of emitters) {
    for (let i = 0; i < perEmitter; i++) {
      const a = (2 * Math.PI * (i + 0.5)) / perEmitter;
      const d = [Math.cos(a), Math.sin(a)];
      // The ring of the bulb's light this ray stands for: as wide as it is far from the axis's way.
      const w = Math.abs(d[0] * up[1] - d[1] * up[0]);
      total += w;
      const t = glass ? exitT(glass, e, d) : 0;
      queue.push({ o: [e[0] + d[0] * t, e[1] + d[1] * t], d, rgb: light.slice(), order: 0, bounced: false, skip: -1, skipT: 0, w });
    }
  }
  const SEGMENTS_MAX = 8000;
  while (queue.length && segments.length < SEGMENTS_MAX) {
    const ray = /** @type {(typeof queue)[number]} */ (queue.shift());
    const energy = luminance(ray.rgb) / lum0;
    const hit = nearest(geo, ray.o, ray.d, ray.skip, ray.skipT);
    const top = Math.max(...ray.rgb) || 1;
    const shown = ray.rgb.map((c) => c / top);
    if (!hit) {
      const end = [ray.o[0] + ray.d[0] * reach, ray.o[1] + ray.d[1] * reach];
      segments.push({ x1: ray.o[0], y1: ray.o[1], x2: end[0], y2: end[1], rgb: shown, energy, order: ray.order, bounced: ray.bounced, escaped: true });
      const along = ray.d[0] * up[0] + ray.d[1] * up[1];
      const share = ray.w * energy;
      if (along > 0.5) out.up += share;
      else if (along < -0.5) out.down += share;
      else out.side += share;
      continue;
    }
    const p = [ray.o[0] + ray.d[0] * hit.t, ray.o[1] + ray.d[1] * hit.t];
    segments.push({ x1: ray.o[0], y1: ray.o[1], x2: p[0], y2: p[1], rgb: shown, energy, order: ray.order, bounced: ray.bounced, escaped: false });
    if (hit.owner < 0 || ray.order >= depth) continue;
    const wall = geo.walls[hit.owner];
    const col = wall.rgb;
    const op = Math.min(1, Math.max(0, wall.opacity));
    // Through: what the wall lets by, in its colour. Back: what it doesn't, in its colour too,
    // less what a dark colour eats.
    const through = ray.rgb.map((c, k) => c * (1 - op) * col[k]);
    const back = ray.rgb.map((c, k) => c * op * col[k] * ALBEDO);
    // Past the wall: hits on it within its thickness are the same wall.
    const skipT = 2.5 * wall.width + 0.5;
    const next = { order: ray.order + 1, skip: hit.owner, skipT, w: ray.w };
    if (luminance(through) / lum0 >= DIMMEST) queue.push({ ...next, o: p, d: ray.d, rgb: through, bounced: ray.bounced });
    if (luminance(back) / lum0 >= DIMMEST) {
      const [nx, ny] = hit.n;
      const dn = ray.d[0] * nx + ray.d[1] * ny;
      const r = [ray.d[0] - 2 * dn * nx, ray.d[1] - 2 * dn * ny];
      queue.push({ ...next, o: p, d: r, rgb: back, bounced: true });
    }
  }
  if (total > 0) {
    out.down /= total;
    out.side /= total;
    out.up /= total;
  }
  out.lost = Math.max(0, 1 - out.down - out.side - out.up);
  return { segments, out };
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

/** How far a ray from inside a closed outline goes before it leaves it (0: no crossing). */
function exitT(outline, o, d) {
  let best = Infinity;
  for (let i = 0; i < outline.length; i++) {
    const [ax, ay] = outline[i];
    const [bx, by] = outline[(i + 1) % outline.length];
    const ex = bx - ax;
    const ey = by - ay;
    const den = d[0] * ey - d[1] * ex;
    if (Math.abs(den) < 1e-12) continue;
    const t = ((ax - o[0]) * ey - (ay - o[1]) * ex) / den;
    const u = ((ax - o[0]) * d[1] - (ay - o[1]) * d[0]) / den;
    if (t > 1e-6 && u >= 0 && u <= 1) best = Math.min(best, t);
  }
  return Number.isFinite(best) ? best : 0;
}
