---
name: easycad
description: Work on EasyCAD projects (3D-printed lamps, vases and other custom-toolpath prints) through the EasyCAD connector — open .easycad files, change settings or the recipe, compare design variants side by side, path-trace renders, export G-code. Use whenever the user mentions EasyCAD, a .easycad file, a lamp or shade design, or asks for renders or G-code of a project.
---

# Working with EasyCAD through the connector

EasyCAD is a parametric modeller for 3D printing: a project (`.easycad`) is a recipe (text) plus
settings' values; the app turns it into shapes, toolpaths, G-code and path-traced renders. The
connector's tools drive the live app in a browser of its own on this computer: no clicks, no
screenshots of the app, no file dialogs, no downloads folder.

## The loop

1. **`open_project`** with the file's path (the user's folder, e.g. `…/Mosso/Mosso_lamp_300.easycad`).
   Its folder becomes where everything is written (relative paths go there).
2. **Change** what's asked:
   - settings: `list_settings` with a `filter` (a lamp has hundreds: `cone.`, `opening`,
     `pattern`), then `set_settings` with names and values in their own units;
   - colours, materials and the bulb: `set_looks`;
   - light, camera, wall/floor/ceiling, quality: `render_settings` with `update`;
   - taken apart: `set_assembly` (1 = exploded);
   - anything the settings can't do: `read_recipe`, then `edit_recipe` (exact text).
   Every change answers with errors, if any: read them before going on.
3. **Check** cheaply: `look` (the 3D view, instant) after shape changes.
4. **Compare** design options with **`sheet`**: one labelled picture of up to 24 variants, each
   `{ label, values, looks, render }` on top of the project; the project goes back as it was
   afterwards. `how: 'look'` is instant; `how: 'preview'` is a quick render with the light and
   the wall as set (a few seconds each on a laptop's graphics card).
5. **Render** with `render`: it writes `<out>.png`, `<out>-denoised.png` and `<out>.easycad` (the
   project exactly as rendered, to reopen or re-render later). A full render can take minutes:
   the call returns after `wait_seconds` with its progress and the render goes on, writing its
   files when done; `render_status` waits for it. Don't poll in a tight loop: wait 50–300 s.
6. **Keep variants as files**: anything the user may want again goes to `save_project` under a
   telling name (`Mosso_lamp_300-bordeaux.easycad`). Never leave a version only in the app.
7. **G-code**: `export_files` (every part's G-code; the P1P's also as `.gcode.3mf` for Bambu
   Connect).

## Camera and picture

- `azimuth` (0 front, 90 right side), `elevation` (degrees; −10 to −20 is "slightly from below",
  15–25 "slightly from above"), `zoom` (1 fits the lamp). Or `fit: true` for the view in
  `render_settings.camera.view` (front, three-quarter, side, below, above, top).
- `aspect` is width / height (default 4:3); `size` is the longer side in pixels; `samples` per
  pixel (100–500 for a final picture, 16–32 for a quick one).
- The camera used is kept with the project (`save_project`), so a re-render matches.

## Light and colour, what to expect

- `render_settings`: `light` (bulb on), `lumens` (806 is a 60 W bulb; 1500–2000 makes a shade
  glow through more), `kelvin` (2700 warm), `room` (light round the lamp, 0–1), `exposure`.
- A wall behind the lamp: `{ "wall": { "on": true, "distance": 300 } }` (mm from the axis).
- A coloured shade shows its colour mostly by light passing through it: with the bulb off (an
  exploded view) a red see-through shade looks dark or grey; raise `room`, add a wall, or light
  it.
- Colours are `#rrggbb` per part (`set_looks`), with `opacity` and a `material.plastic` (`pc` clear
  polycarbonate, `petg`, `pla`, `pla-matte`, …).

## Lamps

The Lamp template's parts are shades (`main`, `cone`, …), each with settings under its name:
`<part>.shape` (cone, bell, dome, sphere, flat sphere, tube, in-out…), `<part>.opening`
(diameter, mm), `<part>.length`, `<part>.fillet`, `<part>.end_straight` / `end_len` (a straight
end), `<part>.pattern_*` (the woven pattern). The socket and bulb: `socket`, `socket_turned`
(bulb pointing up), `set_looks.bulb`. A robot-printed lamp has no overhang limit.

## When something's missing

If no setting or recipe change can do what's asked, say so plainly: it's an app change for the
EasyCAD developer (a Claude Code session on the repository), not something to work around.
