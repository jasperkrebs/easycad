# Fruit bowl

*9 Dec 2026, the owner's: a footed bowl after a spun-metal one: a wide, nearly flat dish on a
narrow stepped foot. For the Ginger G1. Built from the steps EasyCAD has: the Lampshade's vase
mode with overhang compensation, the Coil's drawing tool, start and brim. No new engine step.*

One continuous line in vase mode: up the foot, in to the waist, out over the dish to the rim.
Open through the middle (the hollow foot shows through), or closed underneath with a bottom. The
printed layers are its rings.

The default (500 mm across, 120 mm tall, a 170 mm foot, a 54 mm waist; 6 × 2.5 mm, 120 mm³/s):
96 layers, about 1,000 cm³ of plastic (roughly 1.2 kg), about 2 h 20 min. Its dish leans about 76–77° from upright at
its flattest, past the 70° warning, on purpose: the owner expects to print flatter than the photo
with the right compensation.

## Editor

The profile (`profile`) is drawn in the settings window with the Coil's drawing tool, now shared
(`web/js/profile-editor.js`, given to the settings window as the Fruit bowl's `custom` editor in
`web/js/fruit-bowl.js`). It edits exactly the recipe's setting.

- **One profile** drawn on both sides of the axis: radius to the bead's middle against height
  0..1, the bead's width shaded. True to shape to start with (a wide, low bowl), or stretched.
  Zoom (wheel, pinch) and pan.
- **Handles:** drag (snapped to 0.5 mm, finer zoomed in), double-click to add or remove; each
  smooth, a corner, or with its own tangent arms, joined or split (`table_graph`'s rows); the
  selected handle's radius, height and tangent angle; the foot's outside Ø.
- **Red** where the wall leans past **Warn past** (`max_overhang`).

## The bowl

- **The profile** is read every half millimetre of height through `table_graph`, the same curve
  the editor draws, and printed by `vase_revolve`, turn by turn.
- **Overhang compensation** as the Lampshade's: where the wall leans, each turn rises less than a
  layer and is still extruded for a whole layer (`layer height`), or prints wider (`width`, up to
  `max_width` lines); the extra scaled by (lean / pivot)^steep (`strength`, `steep`, `pivot`).
  Default: 86 %, 0.85, 73°. At the default dish's 75° each turn rises about 0.9 mm and steps
  about 3.3 mm out: each 6 mm bead about 55 % on the one below.
- **Slicing along the surface** (experimental, the Lampshade's): each turn steps a layer along the
  wall instead of up it, so every bead lies on the one before wherever the wall goes; its own
  strength, 0 to start with.
- **Where it runs flat** (from `flat_from`, full at 90°): its own flow (0: the wall's), and the part
  fan at its own level (the wall's elsewhere, off below `fan_from`).
- **Start:** a flat first ring on the bed (its own height and extrusion) with the spiral climbing
  onto it, or the spiral ramping up from the bed with a steady pellet start; the Coil's.
- **Bottom:** open (the default: the flat ring or the ramp above), or a **fillet**, the Vessel's:
  a spiral from the middle out to `fillet` mm inside the foot, `first_h` on the bed, then the
  wall from its edge at the same height, rounding up along a quarter circle (tilted to meet a
  foot that leans out) into the drawn profile `fillet` up. One line from the middle of the
  bottom to the rim, no travel. Within the fillet the drawn profile is replaced: a foot that
  flares out at the base (the default's 82 → 74 mm over 10 mm) loses the flare, so a smaller
  fillet keeps more of it. No layer-height compensation in the fillet (it steps out a turn at a
  time, a full layer each), and its lean isn't counted for the overhang warning. (21 Dec: first
  stacked layers of flat spiral, then rings; both left gaps or steps under the wall's first turn.)
- **Scallops** (since 21 Dec 2026, off by default): the wall's turns from `scallop_from` (mm; 0
  the whole wall above its first turn or the fillet) push out in U-shaped scallops (`scallops` round the wall, `scallop_reach` out,
  `scallop_shape` the U), printed in the air so they droop as they cool, with `scallop_gap` mm
  of line on the turn below between them. `scallop_shift` moves them round each turn by that
  share of a scallop: 50 % sets each turn's between the last's, so they cross; 0 stacks them.
  `wave` with a bump (an engine option), its own phase, so the crossing follows the spiral.
- **Brim:** round the first turn, printed before it, the Coil's settings.
- **Checks:** the wall leaning past the warning; wider than the Ginger's bed.
- **Export:** the profile turned round, as STEP.

## Open

- A test print: how flat the dish can go with layer-height compensation, the fan and the slower
  flow; whether surface slicing helps.
- Maybe a foot that steps (the photo's rings), or a closed middle, if wanted (left out: rings from
  the layers alone, open through the middle).
