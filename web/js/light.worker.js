// The plan's light, worked out off the page's thread (light2d.js): a scene comes in, the picture so
// far goes back after each batch, until it's sharp enough or another scene comes in.

import { makeLight } from './light2d.js';

/** Particles per batch, and in all. */
const BATCH = 6000;
const TOTAL = 90000;

let current = 0;

self.onmessage = (e) => {
  const { id, scene, total = TOTAL } = e.data || {};
  current = id;
  if (!scene) return;
  let sim;
  try {
    sim = makeLight(scene);
  } catch (err) {
    self.postMessage({ id, error: String(err && err.message ? err.message : err) });
    return;
  }
  const next = () => {
    // A newer scene came in: this one's dropped.
    if (current !== id) return;
    try {
      sim.run(BATCH);
    } catch (err) {
      self.postMessage({ id, error: String(err && err.message ? err.message : err) });
      return;
    }
    const res = sim.result();
    const done = res.photons >= total;
    // Copies, so the batches go on into the grids kept here.
    self.postMessage({ id, done, result: { ...res, orders: res.orders.map((g) => g.slice()) } });
    // Between batches the next message (a newer scene) can come in.
    if (!done) setTimeout(next, 0);
  };
  next();
};
