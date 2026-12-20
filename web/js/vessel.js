// The Vessel's drawn profile in its settings window (docs/templates.md, "Vessel"): with the
// Profile set to "curve", its `curve` setting drawn with handles, the Coil's drawing tool
// (profile-editor.js) with one profile on both sides of the axis, true to shape: drag a handle,
// double-click to add or remove one, each smooth, a corner or with its own tangents. It edits
// exactly the recipe's `curve` setting, which the recipe revolves (round the cross-section).

import { profileEditor } from './profile-editor.js';

/**
 * Whether an engine result is a Vessel with a drawable curve (the template, its variants and
 * projects saved from it: by its settings, not its name).
 * @param {{ params?: any[] } | null | undefined} result
 */
export const isVesselProject = (result) => {
  const names = new Set((result?.params ?? []).map((p) => p.name));
  return names.has('curve') && names.has('profile_kind');
};

/** Redraws of the editor on screen (it reads the other settings live). */
const redraws = new Set();

/** Redraws the Vessel's editor: after each engine run. */
export function vesselRedraw() {
  for (const f of redraws) f();
}

/**
 * The Vessel's editor, by setting name, for renderSettings' `custom` option.
 * @param {any[]} params the engine's ParamInfo list
 * @param {Record<string, any>} values the current values (read live)
 */
export function vesselEditors(params, values) {
  redraws.clear();
  const val = (name) => values[name] ?? params.find((q) => q.name === name)?.value;
  const num = (name, fallback) => (Number.isFinite(Number(val(name))) ? Number(val(name)) : fallback);
  return {
    curve: (p, value, change) =>
      profileEditor(p, change, {
        val,
        num,
        redraws,
        names: { inside: 'curve' },
        heightDefault: 60,
        minR: 2,
        stemLabel: 'Bottom Ø',
        title: 'Curve',
        stretch: false,
        canvasHeight: 300,
      }),
  };
}
