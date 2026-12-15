// The view's height on a phone, set by dragging the grip under it (kept on the device). Small,
// the view keeps only its first row of buttons, so the settings get the room; a double tap on
// the grip switches between small and the size it had.

const KEY = 'easycad.viewHeight';
const SMALL = 0.2; // of the screen's height
const COMPACT_PX = 200; // a view this low drops its play and colour rows

/** The height the view may have: from 110 px to 70 % of the screen. */
export function clampHeight(px, screen) {
  return Math.round(Math.min(Math.max(px, 110), Math.max(110, screen * 0.7)));
}

/**
 * Wires the grip under the view.
 * @param {HTMLElement} grip
 * @param {HTMLElement} stage the view's stage (its height is what's set)
 */
export function wireViewSize(grip, stage) {
  const root = document.documentElement;
  const set = (px) => {
    if (px === null) root.style.removeProperty('--view-h');
    else root.style.setProperty('--view-h', `${clampHeight(px, innerHeight)}px`);
    const h = px === null ? stage.getBoundingClientRect().height : clampHeight(px, innerHeight);
    document.body.classList.toggle('view-compact', px !== null && h < COMPACT_PX);
    grip.setAttribute('aria-valuenow', String(Math.round(h)));
  };
  const save = (px) => {
    try {
      if (px === null) localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, String(Math.round(px)));
    } catch {}
  };
  let saved = null;
  try {
    const v = Number(localStorage.getItem(KEY));
    if (v > 0) saved = v;
  } catch {}
  set(saved);
  let before = saved; // the size to go back to from small

  let drag = null;
  grip.addEventListener('pointerdown', (e) => {
    drag = { y: e.clientY, h: stage.getBoundingClientRect().height, id: e.pointerId };
    grip.setPointerCapture(e.pointerId);
    grip.classList.add('dragging');
    e.preventDefault();
  });
  grip.addEventListener('pointermove', (e) => {
    if (drag && e.pointerId === drag.id) set(drag.h + e.clientY - drag.y);
  });
  const end = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const moved = Math.abs(e.clientY - drag.y) > 3;
    drag = null;
    grip.classList.remove('dragging');
    if (!moved) return;
    saved = stage.getBoundingClientRect().height;
    before = saved;
    save(saved);
  };
  grip.addEventListener('pointerup', end);
  grip.addEventListener('pointercancel', end);
  grip.addEventListener('dblclick', () => {
    const small = innerHeight * SMALL;
    if (stage.getBoundingClientRect().height <= small + 4) {
      // Back to the size it had, or the usual one when it was dragged small.
      saved = before !== null && before > small + 4 ? before : null;
    } else {
      before = saved;
      saved = small;
    }
    set(saved);
    save(saved);
  });
  grip.addEventListener('keydown', (e) => {
    const step = e.key === 'ArrowUp' ? -20 : e.key === 'ArrowDown' ? 20 : 0;
    if (!step) return;
    e.preventDefault();
    saved = clampHeight(stage.getBoundingClientRect().height + step, innerHeight);
    before = saved;
    set(saved);
    save(saved);
  });
  addEventListener('resize', () => set(saved));
}
