// The coil lamp's physics (docs/coil.md, "Physics"): how a coil printed with a weakly bonded band
// settles under its own weight, standing (the uplight tips over) or hanging from two cords (the
// pendant's U). Shared by the Coil Sketcher (web/coil-sketcher/) and the Coil project's settings
// window (coil.js). No DOM, no three.js: plain numbers in, plain numbers out.
// Or hung from one cord in its middle, both ends free.
//
// Released layers: between S.relFrom and S.relTo, or where S.relAt(z) says (the Coil project's
// predicted slips, any number of sections).
//
// The model: each group of printed turns above the first released layer is a rigid ring; rings
// are joined by springs that open (two angles) and lift apart (a gap). A released turn is a coil
// spring of the bead itself (torsion of a w × h bead). The settled shape is the one with the least
// energy (springs plus weight, plus the cords' and fittings' penalties), found by L-BFGS.
export const CoilCore = (() => {
  const TAU = Math.PI * 2, G = 9.81;
  function monotoneSpline(xs, ys) {
    const n = xs.length;
    if (n === 1) return () => ys[0];
    const d = [], m = new Array(n);
    for (let i = 0; i < n - 1; i++) d.push((ys[i + 1] - ys[i]) / Math.max(1e-9, xs[i + 1] - xs[i]));
    m[0] = d[0]; m[n - 1] = d[n - 2];
    for (let i = 1; i < n - 1; i++) m[i] = d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2;
    for (let i = 0; i < n - 1; i++) {
      if (d[i] === 0) { m[i] = 0; m[i + 1] = 0; continue; }
      const a = m[i] / d[i], b = m[i + 1] / d[i], s = a * a + b * b;
      if (s > 9) { const t = 3 / Math.sqrt(s); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; }
    }
    return x => {
      if (x <= xs[0]) return ys[0];
      if (x >= xs[n - 1]) return ys[n - 1];
      let i = 0; while (x > xs[i + 1]) i++;
      const h = xs[i + 1] - xs[i], t = (x - xs[i]) / h, t2 = t * t, t3 = t2 * t;
      return (2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h * m[i] + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h * m[i + 1];
    };
  }
  // EasyCAD's smooth graph (crates/core/src/field.rs, Graph::smooth): each point's slope the
  // weighted harmonic mean of the slopes either side, level at both ends. The Coil project uses
  // it (S.levelEnds), so the physics sees the same shape the engine prints.
  function levelSpline(xs, ys) {
    const n = xs.length;
    if (n === 1) return () => ys[0];
    const h = [], d = [], m = new Array(n).fill(0);
    for (let k = 0; k < n - 1; k++) { h.push(xs[k + 1] - xs[k]); d.push(h[k] > 1e-12 ? (ys[k + 1] - ys[k]) / h[k] : 0); }
    for (let k = 1; k < n - 1; k++) {
      const a = d[k - 1], b = d[k];
      if (h[k - 1] > 1e-12 && h[k] > 1e-12 && a * b > 0) { const w1 = 2 * h[k] + h[k - 1], w2 = h[k] + 2 * h[k - 1]; m[k] = (w1 + w2) / (w1 / a + w2 / b); }
    }
    return x => {
      if (x <= xs[0]) return ys[0];
      if (x >= xs[n - 1]) return ys[n - 1];
      let i = 0; while (x > xs[i + 1]) i++;
      const hh = xs[i + 1] - xs[i]; if (hh < 1e-9) return ys[i + 1];
      const t = (x - xs[i]) / hh, t2 = t * t, t3 = t2 * t;
      return (2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * hh * m[i] + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * hh * m[i + 1];
    };
  }
  // EasyCAD's table_graph (crates/core/src/field.rs, Graph::table), point for point: rows
  // [x, y] smooth (as levelSpline), [x, y, 1] a corner, [x, y, 2, slope in, slope out, arm in,
  // arm out] its own tangents (slopes in y per x, arms 0..0.5 of the span, 1/3 a smooth cubic).
  const THIRD = 1 / 3;
  function tableHandles(rows) {
    const pts = rows.map((r, i) => ({ r, i })).sort((a, b) => a.r[0] - b.r[0] || a.i - b.i).map(q => q.r);
    const xs = pts.map(r => Number(r[0])), ys = pts.map(r => Number(r[1])), n = xs.length;
    const h = [], d = [], m = new Array(n).fill(0);
    for (let k = 0; k < n - 1; k++) { h.push(xs[k + 1] - xs[k]); d.push(h[k] > 1e-12 ? (ys[k + 1] - ys[k]) / h[k] : 0); }
    for (let k = 1; k < n - 1; k++) {
      const a = d[k - 1], b = d[k];
      if (h[k - 1] > 1e-12 && h[k] > 1e-12 && a * b > 0) { const w1 = 2 * h[k] + h[k - 1], w2 = h[k] + 2 * h[k - 1]; m[k] = (w1 + w2) / (w1 / a + w2 / b); }
    }
    const mIn = [...m], mOut = [...m], aIn = new Array(n).fill(THIRD), aOut = new Array(n).fill(THIRD), kind = new Array(n).fill(0);
    pts.forEach((r, k) => {
      const t = Number(r[2] ?? 0);
      kind[k] = t;
      if (t === 1) { mIn[k] = k > 0 ? d[k - 1] : 0; mOut[k] = k < n - 1 ? d[k] : 0; }
      else if (t === 2) {
        const si = Number(r[3] ?? 0), so = Number(r[4] ?? si);
        mIn[k] = si; mOut[k] = so;
        aIn[k] = Math.min(0.5, Math.max(0, Number(r[5] ?? THIRD)));
        aOut[k] = Math.min(0.5, Math.max(0, Number(r[6] ?? THIRD)));
      }
    });
    return { xs, ys, mIn, mOut, aIn, aOut, kind, rows: pts };
  }
  function bezierAt(f, span, y0, y1, m0, m1, a0, a1) {
    const c1 = [a0, y0 + m0 * a0 * span], c2 = [1 - a1, y1 - m1 * a1 * span];
    const pt = (t, k, p0, p3) => { const u = 1 - t; return u * u * u * p0 + 3 * u * u * t * c1[k] + 3 * u * t * t * c2[k] + t * t * t * p3; };
    let lo = 0, hi = 1;
    for (let i = 0; i < 60; i++) { const mid = 0.5 * (lo + hi); if (pt(mid, 0, 0, 1) < f) lo = mid; else hi = mid; }
    return pt(0.5 * (lo + hi), 1, y0, y1);
  }
  function tableGraph(rows) {
    const g = tableHandles(rows), { xs, ys, mIn, mOut, aIn, aOut } = g, n = xs.length;
    const f = x => {
      if (!(Number.isFinite(x))) return NaN;
      if (x <= xs[0]) return ys[0];
      if (x >= xs[n - 1]) return ys[n - 1];
      let lo = 0, hi = n - 1;
      while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (xs[mid] <= x) lo = mid; else hi = mid; }
      const span = xs[hi] - xs[lo];
      if (span < 1e-9) return ys[hi];
      const t = Math.min(1, Math.max(0, (x - xs[lo]) / span));
      const m0 = mOut[lo], m1 = mIn[hi];
      if (aOut[lo] !== THIRD || aIn[hi] !== THIRD) return bezierAt(t, span, ys[lo], ys[hi], m0, m1, aOut[lo], aIn[hi]);
      const t2 = t * t, t3 = t2 * t;
      return (2 * t3 - 3 * t2 + 1) * ys[lo] + (t3 - 2 * t2 + t) * span * m0 + (-2 * t3 + 3 * t2) * ys[hi] + (t3 - t2) * span * m1;
    };
    f.handles = g;
    return f;
  }
  // radius to the bead's middle against height; a corner at each sharp handle
  function radiusFn(profile, H, scale, level) {
    const p = [...profile].sort((a, b) => a.u - b.u);
    if (level) { const f = tableGraph(p.map(q => q.row ?? [q.u, q.r])); return z => f(z / H) * scale; }
    const pieces = []; let cur = [p[0]];
    for (let i = 1; i < p.length; i++) { cur.push(p[i]); if (p[i].sharp && i < p.length - 1) { pieces.push(cur); cur = [p[i]]; } }
    pieces.push(cur);
    const fns = pieces.map(g => ({ z1: g[g.length - 1].u * H, f: monotoneSpline(g.map(q => q.u * H), g.map(q => q.r * scale)) }));
    return z => { for (const s of fns) if (z <= s.z1) return s.f(z); return fns[fns.length - 1].f(z); };
  }
  const beadArea = (w, h) => (w - h) * h + Math.PI * (h / 2) ** 2; // EasyCAD's bead model, mm²
  const angDiff = (a, b) => { let d = Math.abs(a - b) % TAU; return d > Math.PI ? TAU - d : d; };

  // every printed layer: height, radius, released?, mass, overhang
  function layers(S) {
    // side A (S.profile) faces the way it bends, side B (S.profile2, or a mirror of A) the outside of the bend.
    // Each turn stays a circle: radius the mean of the two sides, centre shifted e toward the wider side.
    const L = Math.max(4, Math.round(S.H / S.lh)), rf = radiusFn(S.profile, S.H, S.scale, S.levelEnds), rf2 = S.profile2 ? radiusFn(S.profile2, S.H, S.scale, S.levelEnds) : rf, A = beadArea(S.bead, S.lh);
    const rho = S.density * 1e-6, z0 = S.relFrom, z1 = S.relTo, tanM = Math.tan(S.maxOver * Math.PI / 180), out = [];
    for (let l = 0; l < L; l++) {
      const z = (l + 0.5) * S.lh, rA = Math.max(5, rf(z)), rB = Math.max(5, rf2(z)), r = (rA + rB) / 2;
      out.push({ z, r, rA, rB, e: (rA - rB) / 2, rel: l > 0 && (S.relAt ? S.relAt(z) : z >= z0 && z <= z1), mass: TAU * r * A * rho, over: false });
    }
    for (let l = 1; l < L; l++) out[l].over = Math.max(Math.abs(out[l].rA - out[l - 1].rA), Math.abs(out[l].rB - out[l - 1].rB)) > S.lh * tanM + 1e-9;
    return out;
  }
  // stiffness of one released turn against opening about the edge where it still touches, N·mm per
  // radian. A released turn is a coil spring of the bead itself (a w × h rectangle), so opening by θ
  // does two things: it pulls the turn's middle r·θ apart, against the axial stiffness per turn
  // GJ/(2π·r³) = 4·G·J/(π·D³) (twisting the bead), and it tilts the turn, against a coil spring's own
  // bending stiffness per turn, 1/(π·r·(1/GJ + 1/EI)) (the bead twisted and bent in turn round the
  // circle). E is the plastic's own: the owner's prints 31 (hanging) and 36 (its head folded over)
  // fit about 2,500 MPa. A fused hinge (an option) opens over the released arc only, as
  // springs spread along it.
  function turnK(S, r) {
    const G = S.E / (2 * 1.35), a = Math.max(S.bead, S.lh), b = Math.min(S.bead, S.lh), J = (1 / 3) * (1 - 0.63 * b / a) * a * b ** 3;
    return 4 * G * J / (Math.PI * (2 * r) ** 3);
  }
  function interfaceK(S, r) {
    const kA = turnK(S, r);
    if (!S.hinge) {
      const GJ = kA * TAU * r ** 3, EI = S.E * S.bead * S.lh ** 3 / 12;
      return kA * r * r + 1 / (Math.PI * r * (1 / GJ + 1 / EI));
    }
    const half = S.hingeW * Math.PI / 360; let s = 0;
    for (let i = 0; i < 720; i++) { const p = (i + 0.5) / 720 * TAU; if (angDiff(p, 0) > half) s += (1 - Math.cos(p)) ** 2; }
    return kA * r * r * s / 720;
  }

  // the model: everything below the first released layer is the fixed stem; above it, sim rings
  // (groups of layers) joined by hinges whose opening angles are the unknowns
  function makeModel(S, lay) {
    if (S.mount === 'middle') return middleModel(S, lay);
    const L = lay.length, f = lay.findIndex(x => x.rel), iR = f < 0 ? L - 1 : f - 1, n = L - 1 - iR, Ns = Math.min(n, 60);
    const m = { S, lay, iR, Ns, a: [], b: [], r: [], mass: [], off: [], k: [], ks: [], type: [], hinge: [], nHinge: [], phi: S.tipDir * Math.PI / 180 };
    for (let j = 0; j < Ns; j++) {
      const a = iR + 1 + Math.floor(j * n / Ns), b = iR + Math.floor((j + 1) * n / Ns);
      let comp = 0, compS = 0, mass = 0, nh = 0;
      for (let l = a; l <= b; l++) { mass += lay[l].mass; if (lay[l].rel) { comp += 1 / interfaceK(S, lay[l].r); compS += 1 / turnK(S, lay[l].r); nh++; } }
      m.a.push(a); m.b.push(b); m.r.push(lay[b].r); m.mass.push(mass); m.off.push((b - a + 1) * S.lh);
      // 0: fused through, 1: opens about a fused hinge, 2: free (opens toward any side, and can lift apart)
      m.hinge.push(comp > 0); m.type.push(comp > 0 ? (S.hinge ? 1 : 2) : 0); m.k.push(comp > 0 ? 1 / comp : 0); m.ks.push(compS > 0 ? 1 / compS : 0); m.nHinge.push(nh);
    }
    m.stemMass = 0; m.stemMz = 0; m.stemMx = 0; for (let l = 0; l <= iR; l++) m.stemMass += lay[l].mass;
    m.th = new Float64Array(Ns); m.tb = new Float64Array(Ns); m.ts = new Float64Array(Ns); m.C = new Float64Array(Ns * 3); m.U = new Float64Array(Ns * 3); m.V = new Float64Array(Ns * 3);
    m.RE = new Float64Array(Ns); m.SUF = new Float64Array(Ns + 1); m.root = { c: [0, 0, (iR >= 0 ? lay[iR].z : 0) + (S.lift || 0)], u: [1, 0, 0], v: [0, 1, 0] };
    if (S.baseTilt) { const tl = S.baseTilt * Math.PI / 180, t = [-Math.sin(m.phi), Math.cos(m.phi), 0]; m.root.u = rot(m.root.u, t, tl); m.root.v = rot(m.root.v, t, tl); }
    m.drag = null;
    // a light fitted inside each end: its weight sits endIn mm in from the end face, on the axis
    m.endM = S.lightMode === 'ends' ? (S.endG || 0) / 1000 : 0; m.endIn = S.endIn || 30;
    m.eR = iR >= 0 ? lay[iR].e : 0; m.e = m.b.map(b => lay[b].e); m.de = m.e.map((e, j) => e - (j ? m.e[j - 1] : m.eR));
    { const cb = Math.cos(m.phi), sb = Math.sin(m.phi); m.root.c = [m.root.c[0] + m.eR * cb, m.root.c[1] + m.eR * sb, m.root.c[2]]; }
    // a pendant hangs from two cords: the first end pivots on cord A (its tilt is three more unknowns),
    // the last end is tied to cord B
    m.hang = S.mount === 'hang';
    if (m.hang) {
      // cords: tops fixed in the ceiling, length fixed; a cord can swing and go slack but never push
      const Lc = S.cordLen, top = S.hangZ + Lc;
      m.TA = [-S.span / 2, 0, top]; m.TB = [S.span / 2, 0, top]; m.Lc = Lc; m.A = [-S.span / 2, 0, S.hangZ]; m.B = [S.span / 2, 0, S.hangZ];
      // unknowns at the first end: its tilt (rv, three) and how far its cord swings (sw, two)
      m.base = { u: [1, 0, 0], v: [0, -1, 0] }; m.rv = new Float64Array(5); m.rootOff = iR >= 0 ? lay[iR].z : 0;
      // rigid fittings: each end is held at the cord's end with its axis fixed, angled in by fitAngle;
      // the first end is set, the last end is pulled to its fitting's position and direction
      m.rigid = S.holdEnds === 'rigid';
      if (m.rigid) { const b = (S.fitAngle || 0) * Math.PI / 180; m.rv[1] = -b; m.betaB = b; }
      setRoot(m);
    }
    m.step = 0.3; m.settled = false; m.iters = 0;
    return m;
  }
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  function rot(v, t, b) { const c = Math.cos(b), s = Math.sin(b), tv = cross(t, v), d = (t[0] * v[0] + t[1] * v[1] + t[2] * v[2]) * (1 - c); return [v[0] * c + tv[0] * s + t[0] * d, v[1] * c + tv[1] * s + t[1] * d, v[2] * c + tv[2] * s + t[2] * d]; }
  const nrm = a => { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
  // next ring from the previous one: lift by the group's height (plus any gap it pulls open),
  // then open about the edge where the turns still touch. A hinge joint opens about the fused hinge;
  // a free joint's opening (a, b) points to the side where it touches, so it can open toward any side.
  function adv(m, j, c, u, v, a, b, s, o) {
    const t0 = m.type[j], n = cross(u, v), g = m.off[j] + (t0 === 2 ? s : 0);
    const de = m.de ? m.de[j] : 0, ce = Math.cos(m.phi) * de, se = Math.sin(m.phi) * de;
    let c1 = [0, 1, 2].map(w => c[w] + n[w] * g + ce * u[w] + se * v[w]), uu = u, vv = v, th = 0, ph = m.phi;
    if (t0 === 1) th = a; else if (t0 === 2) { th = Math.hypot(a, b); ph = Math.atan2(b, a); }
    if (th > 1e-12) {
      const cf = Math.cos(ph), sf = Math.sin(ph), r = m.r[j];
      const d = [cf * u[0] + sf * v[0], cf * u[1] + sf * v[1], cf * u[2] + sf * v[2]], t = nrm([-sf * u[0] + cf * v[0], -sf * u[1] + cf * v[1], -sf * u[2] + cf * v[2]]);
      const H = [c1[0] + r * d[0], c1[1] + r * d[1], c1[2] + r * d[2]], rc = rot([c1[0] - H[0], c1[1] - H[1], c1[2] - H[2]], t, th);
      c1 = [H[0] + rc[0], H[1] + rc[1], H[2] + rc[2]]; uu = rot(u, t, th); vv = rot(v, t, th);
    }
    o.c = c1; o.u = uu; o.v = vv;
  }
  // spring energy of a joint: opening θ and, on a free joint, a gap s lifting the whole turn
  // (per released turn ½·k·(s + r·θ)² with k the turn's axial stiffness, plus ½·kb·θ² tilting it)
  function springE(m, j, a, b, s) {
    const t = m.type[j];
    if (t === 1) return 0.5 * m.k[j] * a * a;
    if (t === 2) { const th = Math.hypot(a, b), r = m.r[j]; return 0.5 * m.ks[j] * (s * s + 2 * s * r * th) + 0.5 * m.k[j] * th * th; }
    return 0;
  }
  const C8 = [], S8 = []; for (let q = 0; q < 8; q++) { C8.push(Math.cos(q * Math.PI / 4)); S8.push(Math.sin(q * Math.PI / 4)); }
  const WF = 50, WD = 2, WP = 400, WR = 30; // floor contact, your hand, the cord's tie, N/mm
  function rotV(x, w) { const a = Math.hypot(w[0], w[1], w[2]); return a < 1e-12 ? x : rot(x, [w[0] / a, w[1] / a, w[2] / a], a); }
  function setRoot(m) {
    if (!m.hang) return;
    const w = [m.rv[0], m.rv[1], m.rv[2]], u = rotV(m.base.u, w), v = rotV(m.base.v, w), n = cross(u, v);
    const d = nrm([m.rv[3], m.rv[4], -1]); m.A = [m.TA[0] + d[0] * m.Lc, m.TA[1] + d[1] * m.Lc, m.TA[2] + d[2] * m.Lc];
    const sh = m.eR - m.lay[0].e, cb = Math.cos(m.phi) * sh, sb = Math.sin(m.phi) * sh;
    m.root = { c: [0, 1, 2].map(w => m.A[w] + n[w] * m.rootOff + cb * u[w] + sb * v[w]), u, v };
  }
  // the fused end below the first released layer, hanging from cord A: its weight at its middle
  function endE(m) { if (!m.hang) return 0; const n = cross(m.root.u, m.root.v); return m.stemMass * G * (m.A[2] + n[2] * m.rootOff / 2) + m.endM * G * (m.A[2] + n[2] * m.endIn); }
  function ringE(m, j, c, u, v) {
    let e = m.mass[j] * G * c[2]; const r = m.r[j], fl = m.S.bead / 2;
    if (m.endM && j === m.Ns - 1) { const n = cross(u, v); e += m.endM * G * (c[2] - n[2] * (m.endIn - m.S.lh / 2)); }
    if (m.hang && j === m.Ns - 1) {
      if (m.rigid) { const n = cross(u, v), nb = [Math.sin(m.betaB), 0, Math.cos(m.betaB)], r = m.r[j]; e += WR * ((c[0] - m.B[0]) ** 2 + (c[1] - m.B[1]) ** 2 + (c[2] - m.B[2]) ** 2) + WR * r * r * ((n[0] - nb[0]) ** 2 + (n[1] - nb[1]) ** 2 + (n[2] - nb[2]) ** 2); }
      else { const x = Math.hypot(c[0] - m.TB[0], c[1] - m.TB[1], c[2] - m.TB[2]) - m.Lc; if (x > 0) e += WP * x * x; }
    }
    if (m.drag && m.drag.j === j) { const T = m.drag.T; e += WD * ((c[0] - T[0]) ** 2 + (c[1] - T[1]) ** 2 + (c[2] - T[2]) ** 2); }
    for (let q = 0; q < 8; q++) { const z = c[2] + r * (C8[q] * u[2] + S8[q] * v[2]); if (z < fl) e += WF * (fl - z) ** 2; }
    return e;
  }
  const fr = { c: 0, u: 0, v: 0 };
  function fkAll(m) {
    if (m.middle) return fkAll(m.halves[0]) + fkAll(m.halves[1]);
    setRoot(m);
    if (m.pl) return endE(m) + planarE(m, m.pl.x, WR, null, true);
    let c = m.root.c, u = m.root.u, v = m.root.v, tot = endE(m);
    for (let j = 0; j < m.Ns; j++) {
      adv(m, j, c, u, v, m.th[j], m.tb[j], m.ts[j], fr); c = fr.c; u = fr.u; v = fr.v;
      for (let w = 0; w < 3; w++) { m.C[j * 3 + w] = c[w]; m.U[j * 3 + w] = u[w]; m.V[j * 3 + w] = v[w]; }
      m.RE[j] = ringE(m, j, c, u, v); tot += m.RE[j] + springE(m, j, m.th[j], m.tb[j], m.ts[j]);
    }
    m.SUF[m.Ns] = 0; for (let j = m.Ns - 1; j >= 0; j--) m.SUF[j] = m.SUF[j + 1] + m.RE[j];
    return tot;
  }
  function downE(m, j, A, B, Sg) {
    let c, u, v;
    if (j === 0) { c = m.root.c; u = m.root.u; v = m.root.v; }
    else { const i = (j - 1) * 3; c = [m.C[i], m.C[i + 1], m.C[i + 2]]; u = [m.U[i], m.U[i + 1], m.U[i + 2]]; v = [m.V[i], m.V[i + 1], m.V[i + 2]]; }
    let e = 0;
    for (let i = j; i < m.Ns; i++) { adv(m, i, c, u, v, i === j ? A : m.th[i], i === j ? B : m.tb[i], i === j ? Sg : m.ts[i], fr); c = fr.c; u = fr.u; v = fr.v; e += ringE(m, i, c, u, v); }
    return e;
  }
  const LIM = Math.PI / 4;
  function clampJ(m, j) {
    const t = m.type[j];
    if (t === 1) { m.th[j] = Math.min(LIM, Math.max(0, m.th[j])); m.tb[j] = 0; m.ts[j] = 0; }
    else if (t === 2) { const q = Math.hypot(m.th[j], m.tb[j]); if (q > LIM) { m.th[j] *= LIM / q; m.tb[j] *= LIM / q; } m.ts[j] = Math.min(m.off[j] * 6, Math.max(0, m.ts[j])); }
    else { m.th[j] = 0; m.tb[j] = 0; m.ts[j] = 0; }
  }
  // the unknowns as one list: each joint's opening (one value on a hinge, three on a free joint),
  // then for a pendant the first end's tilt and its cord's swing
  function unknowns(m) {
    const v = [];
    for (let j = 0; j < m.Ns; j++) { const t = m.type[j]; if (t === 1) v.push([j, 0]); else if (t === 2) v.push([j, 0], [j, 1], [j, 2]); }
    if (m.hang && !m.rigid) for (let q = 0; q < 5; q++) v.push([-1, q]);
    return v;
  }
  const arr = (m, k) => k === 0 ? m.th : k === 1 ? m.tb : m.ts;
  const getX = (m, V) => Float64Array.from(V, ([j, k]) => j < 0 ? m.rv[k] : arr(m, k)[j]);
  function setX(m, V, x) { V.forEach(([j, k], i) => { if (j < 0) m.rv[k] = x[i]; else arr(m, k)[j] = x[i]; }); for (let j = 0; j < m.Ns; j++) clampJ(m, j); }
  // energy slope and curvature along each unknown, by small differences; a joint only changes what hangs after it
  function slopes(m, V, E0) {
    const h = 1e-4, g = new Float64Array(V.length), H = new Float64Array(V.length);
    V.forEach(([j, k], i) => {
      let p, q, oneSided = false;
      if (j < 0) { const x0 = m.rv[k]; m.rv[k] = x0 + h; p = fkAll(m) - E0; m.rv[k] = x0 - h; q = fkAll(m) - E0; m.rv[k] = x0; fkAll(m); }
      else {
        const a = m.th[j], b = m.tb[j], s = m.ts[j], base = m.SUF[j], e0 = springE(m, j, a, b, s);
        const dE = d => { const A = k === 0 ? a + d : a, B = k === 1 ? b + d : b, Sg = k === 2 ? s + d : s; return springE(m, j, A, B, Sg) - e0 + downE(m, j, A, B, Sg) - base; };
        const x0 = k === 0 ? a : k === 1 ? b : s, floor0 = (k === 0 && m.type[j] === 1) || k === 2;
        p = dE(h);
        if (floor0 && x0 - h < 0) { oneSided = true; const p2 = dE(2 * h); g[i] = (4 * p - p2) / (2 * h); H[i] = (p2 - 2 * p) / (h * h); }
        else q = dE(-h);
      }
      if (!oneSided) { g[i] = (p - q) / (2 * h); H[i] = (p + q) / (h * h); }
    });
    return { g, H };
  }
  // ---- Held rigid at both ends: a problem in the ends' own plane, solved there by Newton's method.
  // Chained from one end, the steps above need thousands of rounds to agree with the other end, and
  // may stop short of it or leave the middle lopsided. Each joint here has two unknowns: how far its
  // turn's middle is pulled apart (c) and its tilt (a, either way), with the same springs,
  // ½·k·c² + ½·kb·a², and its two edges can't pass through the turn before (c ≥ r·|a|, a stiff
  // contact). It starts from an even bend, so the same settings always give the same pose.
  const KC = 30; // edges in contact, N/mm
  function planar(m) {
    if (m.flat !== undefined) return m.flat;
    const sp = Math.sin(m.phi);
    m.flat = !!m.rigid && !m.drag && m.type.every(t => t !== 1) && m.de.every(d => Math.abs(d * sp) < 1e-9) && Math.abs((m.eR - m.lay[0].e) * sp) < 1e-9;
    return m.flat;
  }
  // two ways to begin: an even bend from end to end (0), or bent back down at each end first, the
  // turns apart, hanging (1); a coil held close or at a steep angle can rest either way
  function planarStart(m, way) {
    const J = []; for (let j = 0; j < m.Ns; j++) if (m.type[j] === 2) J.push(j);
    const n = J.length, x = new Float64Array(2 * n), side = Math.max(1, Math.round(n / 4)), b = m.betaB;
    for (let i = 0; i < n; i++) {
      const a = !way || n < 8 ? (Math.PI - 2 * b) / n : i < side || i >= n - side ? -b / side : Math.PI / (n - 2 * side);
      x[2 * i] = a; x[2 * i + 1] = 2 * m.r[J[i]] * Math.abs(Math.sin(a / 2)) + (way ? 0.03 * m.r[J[i]] : 0.01);
    }
    m.pl = { J, x, lam: 1e-3, at: new Int32Array(m.Ns).fill(-1), W: 2, way };
    J.forEach((j, i) => { m.pl.at[j] = i; });
  }
  // energy and its slope along every unknown: forward along the chain, then the forces back
  function planarE(m, x, W, g, place) {
    // a half hung from the middle may have its bend's inside the other way round (m.flip)
    const { at } = m.pl, N = m.Ns, fl0 = m.flip || 1, cp = Math.cos(m.phi) * fl0, px = new Float64Array(N), pz = new Float64Array(N), an = new Float64Array(N), fx = new Float64Array(N), fz = new Float64Array(N), tq = new Float64Array(N);
    let X = m.root.c[0], Z = m.root.c[2], A = -m.rv[1], E = 0;
    const n = m.pl.J.length, gl = g ? new Float64Array(2 * n) : null;
    for (let j = 0; j < N; j++) {
      const i = at[j], a = i < 0 ? 0 : x[2 * i], c = i < 0 ? 0 : x[2 * i + 1], h = A + a / 2, len = m.off[j] + c, de = m.de[j] * cp;
      const sx = Math.sin(h) * len, sz = -Math.cos(h) * len; // along the turn's axis, half turned
      X += de * Math.cos(A) + sx; Z += de * Math.sin(A) + sz; A += a; px[j] = X; pz[j] = Z; an[j] = A;
      if (place) { const q = j * 3; m.C[q] = X; m.C[q + 1] = m.root.c[1]; m.C[q + 2] = Z; m.U[q] = fl0 * Math.cos(A); m.U[q + 1] = 0; m.U[q + 2] = fl0 * Math.sin(A); m.V[q] = 0; m.V[q + 1] = -fl0; m.V[q + 2] = 0; }
      if (i >= 0) {
        const ks = m.ks[j], r = m.r[j], kb = Math.max(0, m.k[j] - ks * r * r), l = Math.min(0, c - r * a), q = Math.min(0, c + r * a);
        E += 0.5 * (ks * c * c + kb * a * a + KC * (l * l + q * q));
        // a cord along the bend's inside keeps those edges together: the turns fan, and can't stretch
        const cs = m.innerCord ? m.side : 0, go = cs ? Math.max(0, c + cs * r * a) : 0; E += 0.5 * KC * go * go;
        if (gl) { gl[2 * i] = kb * a + KC * r * (q - l + cs * go); gl[2 * i + 1] = ks * c + KC * (l + q + go); }
      }
      const w = m.mass[j] * G; E += w * Z; fz[j] = w;
      // the floor, under each turn's lower edge
      const rr = m.r[j], fl = m.S.bead / 2, sg = Math.sin(A) > 0 ? -1 : 1, low = Z + sg * rr * Math.sin(A);
      if (low < fl) { E += WF * (fl - low) ** 2; const f = -2 * WF * (fl - low); fz[j] += f; tq[j] += f * sg * rr * Math.cos(A); }
      if (j === N - 1) {
        if (m.endM) { const d = m.endIn - m.S.lh / 2; E += m.endM * G * (Z + Math.cos(A) * d); fz[j] += m.endM * G; tq[j] -= m.endM * G * Math.sin(A) * d; }
        if (m.free) continue; // nothing holds this end
        const ex = X - m.B[0], ez = Z - m.B[2], ta = A - (Math.PI - m.betaB), WA = W * rr * rr;
        E += W * (ex * ex + ez * ez) + WA * ta * ta; fx[j] += 2 * W * ex; fz[j] += 2 * W * ez; tq[j] += 2 * WA * ta;
      }
    }
    if (g) {
      let Fx = 0, Fz = 0, T = 0, Mo = 0;
      for (let j = N - 1; j >= 0; j--) {
        // moments about this turn's middle: from the next turn's, moved over
        if (j < N - 1) Mo += Fz * (px[j + 1] - px[j]) - Fx * (pz[j + 1] - pz[j]);
        Fx += fx[j]; Fz += fz[j]; T += tq[j];
        const i = at[j]; if (i < 0) continue;
        const h = an[j] - x[2 * i] / 2, len = m.off[j] + x[2 * i + 1], sx = Math.sin(h) * len, sz = -Math.cos(h) * len;
        g[2 * i] = gl[2 * i] + T + Mo + 0.5 * (Fz * sx - Fx * sz);
        g[2 * i + 1] = gl[2 * i + 1] + Fx * Math.sin(h) - Fz * Math.cos(h);
      }
    }
    return E;
  }
  function planarStep(m) {
    const p = m.pl, n = p.x.length, g0 = new Float64Array(n), E0 = planarE(m, p.x, p.W, g0);
    if (!n) { m.settled = true; return; }
    const H = new Float64Array(n * n), g1 = new Float64Array(n), g2 = new Float64Array(n), y = Float64Array.from(p.x);
    for (let i = 0; i < n; i++) { const h = i % 2 ? 1e-4 : 1e-6; y[i] = p.x[i] + h; planarE(m, y, p.W, g1); y[i] = p.x[i] - h; planarE(m, y, p.W, g2); y[i] = p.x[i]; for (let k = 0; k < n; k++) H[i * n + k] = (g1[k] - g2[k]) / (2 * h); }
    let ok = false, move = 0;
    for (let tr = 0; tr < 25 && !ok; tr++) {
      // (H + λ·|diagonal|)·d = −g by Cholesky; not positive or no better: more damping
      const L = new Float64Array(n * n), d = new Float64Array(n); let pos = true;
      for (let i = 0; i < n && pos; i++) for (let k = 0; k <= i; k++) {
        let s = (H[i * n + k] + H[k * n + i]) / 2; if (i === k) s += p.lam * (Math.abs(s) + 1e-6);
        for (let q = 0; q < k; q++) s -= L[i * n + q] * L[k * n + q];
        if (i === k) { if (!(s > 0)) { pos = false; break; } L[i * n + i] = Math.sqrt(s); } else L[i * n + k] = s / L[k * n + k];
      }
      if (pos) {
        for (let i = 0; i < n; i++) { let s = -g0[i]; for (let q = 0; q < i; q++) s -= L[i * n + q] * d[q]; d[i] = s / L[i * n + i]; }
        for (let i = n - 1; i >= 0; i--) { let s = d[i]; for (let q = i + 1; q < n; q++) s -= L[q * n + i] * d[q]; d[i] = s / L[i * n + i]; }
        let big = 0; for (let i = 0; i < n; i += 2) big = Math.max(big, Math.abs(d[i]) / 0.1, Math.abs(d[i + 1]) / 15);
        const st = big > 1 ? 1 / big : 1; for (let i = 0; i < n; i++) y[i] = p.x[i] + st * d[i];
        if (planarE(m, y, p.W, null) <= E0 + 1e-9 * Math.abs(E0)) { ok = true; move = 0; for (let i = 0; i < n; i++) move = Math.max(move, Math.abs(y[i] - p.x[i]) * (i % 2 ? 1 : 50)); p.x.set(y); p.lam = Math.max(1e-9, p.lam * 0.3); }
      }
      if (!ok) p.lam = Math.max(1e-6, p.lam * 5);
    }
    // the ends' tie starts soft, so the coil finds its way to the far end, and ends stiff
    if (p.W < WR) { if (!ok || move < 0.5) { p.W = Math.min(WR, p.W * 4); p.lam = Math.max(p.lam, 1e-4); if (p.lam > 1e3) p.lam = 1e-2; } }
    else if (!ok || move < 1e-4) m.settled = true;
  }
  function planarIterate(m) {
    if (!m.pl) planarStart(m, 0);
    planarStep(m); m.iters++;
    if (m.settled) {
      // the lower of the two poses is where it comes to rest
      const E = planarE(m, m.pl.x, WR, null);
      if (!m.pl.way) { m.first = { x: m.pl.x, E }; planarStart(m, 1); m.settled = false; }
      else if (m.first.E <= E) m.pl.x = m.first.x;
    }
    m.pl.J.forEach((j, i) => { const a = m.pl.x[2 * i]; m.th[j] = a; m.tb[j] = 0; m.ts[j] = Math.max(0, m.pl.x[2 * i + 1] - 2 * m.r[j] * Math.abs(Math.sin(a / 2))); });
    return fkAll(m);
  }

  // ---- Hung from one cord in the middle: the turns round the cord lie on their side, and each half
  // reaches out from there and droops, its end free. Each half is a model of its own, solved in the
  // vertical plane along the coil by the same Newton's method, the bend's inside facing down. The
  // cord holds the coil's top edge, so the whole tilts until its weight is right under it.
  function middleModel(S, lay) {
    const L = lay.length, at = Math.max(0, Math.min(1, S.cordAt ?? 0.5)) * (L - 1), cut = Math.round(at);
    const m = { S, lay, middle: true, cut, aside: (at - cut) * S.lh, phi: S.tipDir * Math.PI / 180, tilt: 0, turns: 0, settled: false, iters: 0, endM: S.lightMode === 'ends' ? (S.endG || 0) / 1000 : 0 };
    const HS = { ...S, mount: 'stand', tipDir: 0, baseTilt: 0, lift: 0 };
    // a layer's `rel` is its joint to the layer below; towards the bed that's the layer above's
    const up = lay.slice(cut).map((q, i) => ({ ...q, rel: i > 0 && q.rel }));
    const down = lay.slice(0, cut + 1).map((q, i) => ({ ...q, rel: i < cut && lay[i + 1].rel, mass: i === cut ? 0 : q.mass })).reverse();
    // side 1 the printed top, side -1 the bed's end
    m.halves = [[up, 1], [down, -1]].map(([l, side]) => { const h = makeModel(HS, l); h.free = true; h.flat = true; h.side = side; h.innerCord = !!S.innerCord; h.flip = -side; h.rv = new Float64Array(5); return h; });
    m.Ns = m.halves[0].Ns + m.halves[1].Ns;
    placeMiddle(m);
    for (const h of m.halves) startHalf(h);
    fkAll(m);
    return m;
  }
  /** Each half's root (its last turn still fused to the middle), for the lamp's tilt. */
  function placeMiddle(m) {
    const t = m.tilt, up = [Math.sin(t), 0, Math.cos(t)], q = m.lay[m.cut], d = q.rB + m.S.bead / 2 - q.e;
    m.P = [0, 0, m.S.hangZ];
    // (the cord sits where it's set, also between two turns)
    m.mid = [0, 1, 2].map(w => m.P[w] - up[w] * d - [Math.cos(t), 0, -Math.sin(t)][w] * m.aside);
    for (const h of m.halves) {
      const ax = [h.side * Math.cos(t), 0, -h.side * Math.sin(t)], u = up.map(v => -v || 0), e = h.eR - q.e, off = h.iR * m.S.lh;
      h.rv[1] = t - h.side * Math.PI / 2;
      h.root = { c: [0, 1, 2].map(w => m.mid[w] + ax[w] * off + u[w] * e), u, v: [0, h.side, 0] };
    }
  }
  /** Begins a half bent evenly down, its end facing the floor. */
  function startHalf(h) {
    h.betaB = 0; planarStart(h, 0); h.pl.W = WR; h.settled = false;
    const n = h.pl.J.length;
    h.pl.J.forEach((j, i) => { const a = -h.side * Math.PI / 2 / n; h.pl.x[2 * i] = a; h.pl.x[2 * i + 1] = 2 * h.r[j] * Math.abs(Math.sin(a / 2)) + 0.01; });
  }
  /** Where a half's weight sits: [mass, mass · x, mass · z], its fused turns and light included. */
  function halfWeight(h) {
    let M = 0, X = 0, Z = 0; const add = (w, c) => { M += w; X += w * c[0]; Z += w * c[2]; }, R = h.root, n = cross(R.u, R.v);
    for (let l = 0; l <= h.iR; l++) { const s = (l - h.iR) * h.S.lh, e = h.lay[l].e - h.eR; add(h.lay[l].mass, [0, 1, 2].map(w => R.c[w] + n[w] * s + R.u[w] * e)); }
    for (let j = 0; j < h.Ns; j++) add(h.mass[j], [h.C[j * 3], 0, h.C[j * 3 + 2]]);
    if (h.endM) { const F = endFrame(h), d = h.endIn; add(h.endM, F.c.map((c, w) => c - F.n[w] * d)); }
    return [M, X, Z];
  }
  function endFrame(h) {
    if (!h.Ns) return { c: h.root.c, n: cross(h.root.u, h.root.v) };
    const e = (h.Ns - 1) * 3; return { c: [h.C[e], h.C[e + 1], h.C[e + 2]], n: cross([h.U[e], h.U[e + 1], h.U[e + 2]], [h.V[e], h.V[e + 1], h.V[e + 2]]) };
  }
  function middleWeight(m) { const a = halfWeight(m.halves[0]), b = halfWeight(m.halves[1]), M = a[0] + b[0]; return { mass: M, x: (a[1] + b[1]) / M, z: (a[2] + b[2]) / M }; }
  function middleIterate(m) {
    m.iters++;
    for (const h of m.halves) if (!h.settled) {
      planarStep(h);
      h.pl.J.forEach((j, i) => { const a = h.pl.x[2 * i]; h.th[j] = a; h.ts[j] = Math.max(0, h.pl.x[2 * i + 1] - 2 * h.r[j] * Math.abs(Math.sin(a / 2))); });
    }
    fkAll(m);
    if (m.halves.every(h => h.settled)) {
      // both at rest: turn the whole until its weight is under the cord, and let them settle again
      const w = middleWeight(m), d = Math.atan2(w.x, Math.max(1, m.P[2] - w.z));
      if (Math.abs(d) < 5e-4 || m.turns >= 40) { m.settled = true; return 0; }
      m.tilt += Math.max(-0.3, Math.min(0.3, d)); m.turns++;
      placeMiddle(m); for (const h of m.halves) { h.settled = false; h.pl.lam = 1e-3; }
      fkAll(m);
    }
    return 0;
  }
  function middleResults(m) {
    const w = middleWeight(m), deg = 180 / Math.PI, ends = m.halves.map(h => Math.asin(Math.max(-1, Math.min(1, -endFrame(h).n[2]))) * deg + 0);
    // past straight down an end faces back in under the lamp
    m.halves.forEach((h, i) => { if (endFrame(h).n[0] * h.side < 0) ends[i] = 180 - ends[i]; });
    let gap = 0; for (const h of m.halves) for (let j = 0; j < h.Ns; j++) if (h.nHinge[j]) gap = Math.max(gap, (2 * h.r[j] * Math.abs(h.th[j]) + h.ts[j]) / h.nHinge[j]);
    const C = coil(m, 24, false), half = m.S.bead / 2; let x0 = Infinity, x1 = -Infinity, low = Infinity;
    for (let i = 0; i < C.n; i++) { x0 = Math.min(x0, C.pts[i * 3]); x1 = Math.max(x1, C.pts[i * 3]); low = Math.min(low, C.pts[i * 3 + 2]); }
    return { mass: w.mass, tilt: m.tilt * deg, ends, gap, width: x1 - x0 + 2 * half, sag: m.P[2] - low + half, low: low - half, released: m.lay.filter(q => q.rel).length, over: m.lay.filter(q => q.over).length };
  }

  // one step: quasi-Newton (L-BFGS, scaled by the curvature along each unknown), with a line search
  function iterate(m) {
    if (m.middle) return middleIterate(m);
    if (!m.Ns) { m.settled = true; return 0; }
    if (planar(m)) return planarIterate(m);
    const V = m.unk || (m.unk = unknowns(m)), E0 = fkAll(m), x = getX(m, V), { g, H } = slopes(m, V, E0), n = V.length;
    const Hd = Float64Array.from(H, (q, i) => 1 / Math.max(q, 1e-9));
    m.mem = m.mem || [];
    if (m.px && m.px.length === n) {
      const sv = x.map((q, i) => q - m.px[i]), yv = g.map((q, i) => q - m.pg[i]); let sy = 0; for (let i = 0; i < n; i++) sy += sv[i] * yv[i];
      if (sy > 1e-12) { m.mem.push([sv, yv, 1 / sy]); if (m.mem.length > 8) m.mem.shift(); }
    }
    // two-loop recursion
    const qv = Float64Array.from(g), al = [];
    for (let k = m.mem.length - 1; k >= 0; k--) { const [sv, yv, rho] = m.mem[k]; let a = 0; for (let i = 0; i < n; i++) a += sv[i] * qv[i]; a *= rho; al[k] = a; for (let i = 0; i < n; i++) qv[i] -= a * yv[i]; }
    for (let i = 0; i < n; i++) qv[i] *= Hd[i];
    for (let k = 0; k < m.mem.length; k++) { const [sv, yv, rho] = m.mem[k]; let b = 0; for (let i = 0; i < n; i++) b += yv[i] * qv[i]; b *= rho; for (let i = 0; i < n; i++) qv[i] += sv[i] * (al[k] - b); }
    let dir = Array.from(qv, q => -q), gd = 0; for (let i = 0; i < n; i++) gd += dir[i] * g[i];
    if (!(gd < 0)) { m.mem = []; dir = Array.from(g, (q, i) => -q * Hd[i]); }
    let big = 0; V.forEach(([j, k], i) => { const cap = j >= 0 && k === 2 ? m.off[j] : 0.15; big = Math.max(big, Math.abs(dir[i]) / cap); });
    // Standing, the whole coil turns at most about 20° a step: a longer one can jump past the pose it
    // would come to rest in (a head folded over sprang back upright).
    if (!m.hang) { let sa = 0, sb = 0; V.forEach(([, k], i) => { if (k === 0) sa += dir[i]; else if (k === 1) sb += dir[i]; }); big = Math.max(big, Math.hypot(sa, sb) / 0.35); }
    let st = big > 1 ? 1 / big : 1, E = E0, ok = false;
    for (let tr = 0; tr < 12; tr++) { setX(m, V, x.map((q, i) => q + st * dir[i])); E = fkAll(m); if (E < E0) { ok = true; break; } st *= 0.4; }
    if (!ok) { setX(m, V, x); fkAll(m); m.mem = []; }
    m.px = x; m.pg = g; m.iters++;
    m.quiet = (E0 - E) < 1e-7 * Math.abs(E0) + 1e-6 ? (m.quiet || 0) + 1 : 0;
    m.fails = ok ? 0 : (m.fails || 0) + 1;
    m.settled = m.fails >= 4 || m.quiet > 8;
    return E;
  }
  function settle(m, max) { for (let i = 0; i < max && !m.settled; i++) iterate(m); fkAll(m); return m; }

  // frame of the coil at a continuous layer position (layer l, fraction f through the turn)
  // frame of the coil at a continuous position p along the spiral, counted in layers (p = layer + fraction
  // of the turn). Ring j sits at p = b[j], the root at p = iR; in between the frame blends smoothly, so the
  // printed spiral stays one unbroken curve however the rings have moved.
  function frameAt(m, p) {
    const lh = m.S.lh;
    if (m.middle) {
      if (p >= m.cut) return frameAt(m.halves[0], p - m.cut);
      const F = frameAt(m.halves[1], m.cut - p); return { c: F.c, u: F.u, v: F.v.map(q => -q) };
    }
    if (!m.Ns || p <= m.iR) {
      const R = m.root, n = cross(R.u, R.v), e = (p - m.iR) * lh, L = m.lay, i = Math.max(0, Math.min(L.length - 1, Math.floor(p))), f = Math.max(0, Math.min(1, p - i)), i2 = Math.min(L.length - 1, i + 1);
      const sh = L[i].e * (1 - f) + L[i2].e * f - m.eR, cb = Math.cos(m.phi) * sh, sb = Math.sin(m.phi) * sh;
      return { c: [0, 1, 2].map(w => R.c[w] + n[w] * e + cb * R.u[w] + sb * R.v[w]), u: R.u, v: R.v };
    }
    const ring = j => j < 0 ? m.root : { c: [m.C[j * 3], m.C[j * 3 + 1], m.C[j * 3 + 2]], u: [m.U[j * 3], m.U[j * 3 + 1], m.U[j * 3 + 2]], v: [m.V[j * 3], m.V[j * 3 + 1], m.V[j * 3 + 2]] };
    const last = m.Ns - 1;
    if (p >= m.b[last]) { // past the top ring: carry on straight along its axis
      const R = ring(last), n = cross(R.u, R.v), e = (p - m.b[last]) * lh;
      return { c: [R.c[0] + n[0] * e, R.c[1] + n[1] * e, R.c[2] + n[2] * e], u: R.u, v: R.v };
    }
    let j = 0; while (p > m.b[j]) j++;
    const p0 = j ? m.b[j - 1] : m.iR, t = (p - p0) / (m.b[j] - p0), P = ring(j - 1), Q = ring(j);
    const lerp = (A, B) => [0, 1, 2].map(w => A[w] * (1 - t) + B[w] * t);
    const c = lerp(P.c, Q.c), u = nrm(lerp(P.u, Q.u)); let v = lerp(P.v, Q.v);
    const d = u[0] * v[0] + u[1] * v[1] + u[2] * v[2]; v = nrm([v[0] - u[0] * d, v[1] - u[1] * d, v[2] - u[2] * d]);
    return { c, u, v };
  }
  // the coil as it stands (opened) or as printed: points, and per point whether it's released
  function coil(m, spt, printed) {
    const lay = m.lay, L = lay.length, half = m.S.hingeW * Math.PI / 360, pts = new Float64Array(L * spt * 3), rel = new Uint8Array(L * spt);
    let k = 0;
    for (let l = 0; l < L; l++) {
      const r0 = lay[l].r, r1 = l + 1 < L ? lay[l + 1].r : r0;
      for (let s = 0; s < spt; s++, k++) {
        const f = s / spt, ps = f * TAU, r = r0 + (r1 - r0) * f;
        // released by height along the spiral itself, so the change from fused to released has no seam
        const zp = (l + 0.5 + f) * m.S.lh, inBand = l > 0 && (m.S.relAt ? m.S.relAt(zp) : zp >= m.S.relFrom && zp <= m.S.relTo);
        rel[k] = inBand && (!m.S.hinge || angDiff(ps, m.phi) > half) ? 1 : 0;
        if (printed) { const e0 = lay[l].e, e = e0 + ((l + 1 < L ? lay[l + 1].e : e0) - e0) * f; pts[k * 3] = e * Math.cos(m.phi) + r * Math.cos(ps); pts[k * 3 + 1] = e * Math.sin(m.phi) + r * Math.sin(ps); pts[k * 3 + 2] = (l + 1 + f) * m.S.lh; continue; }
        const F = frameAt(m, l + f), pa = m.middle ? ps - m.phi : ps, cs = Math.cos(pa) * r, sn = Math.sin(pa) * r;
        for (let w = 0; w < 3; w++) pts[k * 3 + w] = F.c[w] + cs * F.u[w] + sn * F.v[w];
      }
    }
    return { pts, rel, n: k };
  }
  function results(m) {
    if (m.middle) return middleResults(m);
    const lay = m.lay, S = m.S;
    let mx = 0, my = 0, mt = m.stemMass + S.ballast / 1000 + 2 * m.endM;
    if (!m.hang) for (let l = 0; l <= m.iR; l++) { mx += lay[l].mass * lay[l].e * Math.cos(m.phi); my += lay[l].mass * lay[l].e * Math.sin(m.phi); }
    for (let j = 0; j < m.Ns; j++) { mx += m.mass[j] * m.C[j * 3]; my += m.mass[j] * m.C[j * 3 + 1]; mt += m.mass[j]; }
    const base = lay[0].r + S.bead / 2;
    let comOff = Math.hypot(mx / mt - lay[0].e * Math.cos(m.phi), my / mt - lay[0].e * Math.sin(m.phi)), feet = 1;
    if (!m.hang && m.Ns) {
      // An arch: the last end turned right over and flat on the table is a second foot. Then the weight
      // may sit anywhere between the two (off the line between them by less than a foot's radius).
      const e = (m.Ns - 1) * 3, up = m.U[e] * m.V[e + 1] - m.U[e + 1] * m.V[e], foot = m.r[m.Ns - 1] + S.bead / 2;
      if (up < -0.985 && m.C[e + 2] < S.lh + S.bead) {
        const ax = lay[0].e * Math.cos(m.phi), ay = lay[0].e * Math.sin(m.phi), dx = m.C[e] - ax, dy = m.C[e + 1] - ay, px = mx / mt - ax, py = my / mt - ay;
        const t = Math.min(1, Math.max(0, (px * dx + py * dy) / Math.max(1e-9, dx * dx + dy * dy)));
        const off = Math.hypot(px - t * dx, py - t * dy); feet = 2;
        comOff = off * base / Math.min(base, foot);
      }
    }
    const top = m.Ns ? [m.U[(m.Ns - 1) * 3 + 2], m.V[(m.Ns - 1) * 3 + 2]] : [0, 0];
    const nz = m.Ns ? Math.sqrt(Math.max(0, 1 - top[0] ** 2 - top[1] ** 2)) : 1;
    const tip = m.Ns ? Math.acos(Math.max(-1, Math.min(1, cross([m.U[(m.Ns - 1) * 3], m.U[(m.Ns - 1) * 3 + 1], m.U[(m.Ns - 1) * 3 + 2]], [m.V[(m.Ns - 1) * 3], m.V[(m.Ns - 1) * 3 + 1], m.V[(m.Ns - 1) * 3 + 2]])[2]))) * 180 / Math.PI : 0;
    let perLayer = 0, gap = 0, low = Infinity;
    let lift = 0;
    for (let j = 0; j < m.Ns; j++) { if (m.nHinge[j]) { const t = Math.hypot(m.th[j], m.tb[j]) / m.nHinge[j], sg = m.ts[j] / m.nHinge[j]; perLayer = Math.max(perLayer, t); gap = Math.max(gap, 2 * m.r[j] * t + sg); lift = Math.max(lift, sg); } const nz = cross([m.U[j * 3], m.U[j * 3 + 1], m.U[j * 3 + 2]], [m.V[j * 3], m.V[j * 3 + 1], m.V[j * 3 + 2]])[2]; low = Math.min(low, m.C[j * 3 + 2] - m.r[j] * Math.sqrt(Math.max(0, 1 - nz * nz))); }
    void nz;
    let bend = 0; if (m.Ns) { const e = (m.Ns - 1) * 3, nE = cross([m.U[e], m.U[e + 1], m.U[e + 2]], [m.V[e], m.V[e + 1], m.V[e + 2]]), nR = cross(m.root.u, m.root.v); bend = Math.acos(Math.max(-1, Math.min(1, nE[0] * nR[0] + nE[1] * nR[1] + nE[2] * nR[2]))) * 180 / Math.PI; }
    let sag = 0, tA = 0, tB = 0, leanA = 0, leanB = 0, slack = false;
    if (m.hang && m.Ns) {
      const e = (m.Ns - 1) * 3, d = [m.C[e] - m.TB[0], m.C[e + 1] - m.TB[1], m.C[e + 2] - m.TB[2]], dl = Math.hypot(...d), x = dl - m.Lc;
      tB = x > 0 ? 2 * WP * x : 0; slack = x <= 0; leanB = Math.acos(Math.min(1, -d[2] / dl)) * 180 / Math.PI;
      const dA = [m.A[0] - m.TA[0], m.A[1] - m.TA[1], m.A[2] - m.TA[2]]; leanA = Math.acos(Math.min(1, -dA[2] / m.Lc)) * 180 / Math.PI;
      // the cords and the weight balance: cord A takes whatever vertical load cord B doesn't
      // the two cords and the weight balance: cord A takes what cord B doesn't
      const FB = d.map(q => -q / dl * tB); tA = Math.hypot(-FB[0], -FB[1], mt * G - FB[2]);
      let lowZ = Infinity; for (let j = 0; j < m.Ns; j++) { const nz = cross([m.U[j * 3], m.U[j * 3 + 1], m.U[j * 3 + 2]], [m.V[j * 3], m.V[j * 3 + 1], m.V[j * 3 + 2]])[2]; lowZ = Math.min(lowZ, m.C[j * 3 + 2] - m.r[j] * Math.sqrt(Math.max(0, 1 - nz * nz))); }
      sag = m.S.hangZ - lowZ;
    }
    let holdA = 0, holdB = 0, forceB = 0, forceA = 0, missB = 0;
    if (m.hang && m.rigid && m.Ns) {
      // the bending moment each fitting takes: how fast the energy changes if the fitting turns a little
      const h = 1e-4, E0 = fkAll(m), a0 = m.rv[1], b0 = m.betaB;
      m.rv[1] = a0 + h; const Ea = fkAll(m); m.rv[1] = a0; m.betaB = b0 + h; const Eb = fkAll(m); m.betaB = b0; fkAll(m);
      holdA = Math.abs(Ea - E0) / h / 1000; holdB = Math.abs(Eb - E0) / h / 1000;
      const e = (m.Ns - 1) * 3, FB = [m.C[e] - m.B[0], m.C[e + 1] - m.B[1], m.C[e + 2] - m.B[2]].map(q => -2 * WR * q);
      forceB = Math.hypot(...FB); missB = Math.hypot(m.C[e] - m.B[0], m.C[e + 1] - m.B[1], m.C[e + 2] - m.B[2]); forceA = Math.hypot(-FB[0], -FB[1], mt * G - FB[2]);
    }
    let tiltA = 0, tiltB = 0;
    if (m.hang && m.Ns) { const nA = cross(m.root.u, m.root.v), e = (m.Ns - 1) * 3, nB = cross([m.U[e], m.U[e + 1], m.U[e + 2]], [m.V[e], m.V[e + 1], m.V[e + 2]]); tiltA = Math.acos(Math.max(-1, Math.min(1, -nA[2]))) * 180 / Math.PI; tiltB = Math.acos(Math.max(-1, Math.min(1, nB[2]))) * 180 / Math.PI; }
    return { missB, holdA, holdB, forceA, forceB, tiltA, tiltB, sag, tA, tB, leanA, leanB, slack, lift, bend, tip, mass: mt, comOff, feet, base, stands: comOff < base, perLayer: perLayer * 180 / Math.PI, gap, low, released: lay.filter(x => x.rel).length, over: lay.filter(x => x.over).length };
  }
  return { layers, makeModel, iterate, settle, fkAll, coil, results, radiusFn, levelSpline, tableGraph, interfaceK, turnK, beadArea };
})();

/**
 * Starts a model pushed over by `deg` degrees in all (spread over its released joints, toward
 * the bend), and lets it settle again from there. 0 starts it standing straight.
 * @param {any} m a model from CoilCore.makeModel
 * @param {number} deg
 */
export function pushTo(m, deg) {
  // Hung from the middle there's nothing to push: it starts drooping, and rests one way.
  if (m.middle) return;
  let n = 0;
  for (let j = 0; j < m.Ns; j++) if (m.hinge[j]) n++;
  const th = n ? (deg * Math.PI) / 180 / n : 0;
  const ps = m.phi;
  for (let j = 0; j < m.Ns; j++) {
    const on = m.hinge[j] ? 1 : 0;
    m.ts[j] = 0;
    if (m.type[j] === 2) {
      m.th[j] = on * th * Math.cos(ps);
      m.tb[j] = on * th * Math.sin(ps);
    } else {
      m.th[j] = on * th;
      m.tb[j] = 0;
    }
  }
  m.step = 0.3;
  m.settled = false;
  m.mem = [];
  m.px = null;
  m.quiet = 0;
  m.fails = 0;
}

/**
 * Gives a rebuilt model the pose of the one before it, so a changed setting settles from where the
 * coil was. False (nothing kept) when the two don't have the same joints or aren't held alike.
 * @param {any} m the new model
 * @param {any} old the model before it
 */
export function keepPose(m, old) {
  if (m.middle || old.middle) return false;
  if (old.Ns !== m.Ns || old.iR !== m.iR || old.type.join() !== m.type.join() || old.hang !== m.hang || !!old.rigid !== !!m.rigid) return false;
  // The first end's tilt and its cord's swing. Held rigid, its tilt is the setting's own: kept from
  // before, a new angle would turn only the other end.
  if (m.hang && !m.rigid) m.rv.set(old.rv);
  m.th.set(old.th);
  m.tb.set(old.tb);
  m.ts.set(old.ts);
  return true;
}
