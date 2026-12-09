// The Fruit bowl's own editor in its settings window (docs/fruit-bowl.md, "Editor"): its profile
// drawn with handles, the Coil's drawing tool (profile-editor.js) with one profile on both sides of
// the axis, true to shape to start with (a wide, low bowl), the wall red where it leans past the
// project's own warning (`max_overhang`). It edits exactly the recipe's `profile` setting.

import { profileEditor } from './profile-editor.js';

/** The template's project name. */
export const FRUIT_BOWL_PROJECTS = ['Fruit bowl'];

/** Whether an engine result is the Fruit bowl. @param {{ project?: string | null }} result */
export const isFruitBowlProject = (result) => FRUIT_BOWL_PROJECTS.includes(String(result?.project ?? ''));

/** Redraws of the editor on screen (it reads the other settings live). */
const redraws = new Set();

/** Redraws the Fruit bowl's editor: after each engine run. */
export function fruitBowlRedraw() {
  for (const f of redraws) f();
}

/**
 * The Fruit bowl's editor, by setting name, for renderSettings' `custom` option.
 * @param {any[]} params the engine's ParamInfo list
 * @param {Record<string, any>} values the current values (read live)
 */
export function fruitBowlEditors(params, values) {
  redraws.clear();
  const val = (name) => values[name] ?? params.find((q) => q.name === name)?.value;
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  return {
    profile: (p, value, change) =>
      profileEditor(p, change, {
        val,
        num,
        redraws,
        names: { inside: 'profile' },
        maxLean: () => num('max_overhang', 70),
        heightDefault: 120,
        minR: 3,
        stemLabel: 'Foot Ø (outside)',
        title: 'Profile',
        stretch: false,
        canvasHeight: 300,
      }),
  };
}
