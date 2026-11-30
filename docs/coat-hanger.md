# Coat hanger

*28 Nov 2026: EasyGCode's coat hanger rebuilt as a template, simpler (the owner's brief): one
shape, hooks on the front only, two hanging pockets on the back, flows in mm³/s.*

A rounded rectangle (width, depth, corner radius, height) printed in vase mode, one continuous
line from the bed to the top, an open spiral top. Clockwise or counter-clockwise; the seam is the
front's middle (−Y).

## Hooks (EasyGCode's spikes)

At each hook the line turns straight out from the wall (90°), runs along a line width, and turns
straight back in: a staple sticking out `Length` mm, tilted up or down (`Tilt`).

- **Only on the front's flat stretch:** the long side's straight part (the width less the two
  corner radii: a larger radius makes it shorter). Whole hooks only: their places stay half a hook
  in from its ends. `Free at the left/right end` (left is −X, seen from the front) and `Free at
  the bottom/top` (mm) leave room without hooks.
- **Where they go is EasyGCode's**, step for step: as many as `Density` (hooks per cm²) asks over
  that area, each the best of 15 random candidates (the farthest from the hooks so far, seeded:
  the same `Seed` gives the same places), then (`Spread them out evenly`) up to 30 rounds that push
  any two closer than the ideal spacing apart. Each lands on the turn nearest its height, where
  the spiral passes its place. The engine's `scatter` matches EasyGCode's `bestCandidate` and
  `relaxSpacing` to 1e-9 mm (a test against its output).
- **Flows:** out, along the tip and back in, each in mm³/s.
- **Rounded corners** (the owner's ask, 1 Dec): `Fillet where a hook leaves and rejoins the wall`
  (3 mm as it ships, printed at the wall's flow) and `Tip rounding` (100 %: each tip corner
  rounded by half the hook's width, so the tip is a half circle, printed at the tip's flow; 0 %:
  sharp). The ways out and back keep their own flows between the fillets. Done in the engine
  (`spikes(base_fillet, tip_fillet)`: arcs, a point every 15°, smaller where a leg is too short):
  about ten more points a hook, no slower to evaluate (a Grasshopper definition, where each fillet
  is its own object, bogs down instead).
- **Back in** (%, 100 as it ships, the owner's ask after a print: the hook's end kept dragging
  out): where the way back ends. 100 % is the very point where the way out left the wall,
  pressing the hook's end onto its start; 0 % is EasyGCode's staple, back in a hook's width
  further on; in between, part of the way (50 %: half a hook's width on, the two legs
  overlapping by half a line). The wall then carries on from there over the stretch the hook
  skipped (`spikes(close: …)`).
- **Own bead** (`Hook line width`, `Hook layer height`; 0: the wall's): the hook's moves extruded
  for a bigger bead (more plastic on the same moves; the flows then go through that bead, as
  EasyGCode's spike extrusion override). The hook is then that line width across.

## Hanging pockets

The coat hanger hangs upside down on two long flat hooks in the wall; the pockets are what sits on
them. At `Starts at layer` the line leaves the back wall at the first edge of a gap (`Gap in the
back wall`), crosses the inside on a Bézier curve (tangent to the wall, EasyGCode's handles a third
of the way) as far in as `How far in from the back` (mm from the back wall's line; 0 or more
than fits: against the front wall, a line in from it), runs along there (`Pocket length`), and
crosses back to the gap's far edge: a bridge, printed at `Bridge flow`. A few mm in makes only a
shallow slot for the hook's flat end, leaving the front untouched. The layers above shift every point
back to its own place on the plain back wall, step by step over `Back to the plain wall over`
layers (each point's place along the pocket's own length: EasyGCode's tags). Two of them, the same,
`Distance between them` apart (middle to middle, symmetric about the middle). Where a layer shifts
further than `Slower where the shift back leans more than` allows, it prints at that flow
(EasyGCode's hanger overhangs; 0°: never).

Each turn is printed exactly as drawn (the engine's `vase_turns`), so the pocket appears at once on
its layer instead of being blended in over the turn before (as `spiralize` would).

## Speeds

All flows in mm³/s: the wall's, the hook's three, the bridge's, the blend's slow parts' and the
brim's. `Flow where the wall bends` (0: the wall's) prints every stretch that isn't straight slower: the
rounded corners, the pockets' curves and the blend layers' bulges above them, so the bead isn't
pulled in across the bend (the owner saw the corners drag inwards, then asked for the pockets'
bends too). A move counts when the line bends tighter than `Bends tighter than this radius
count` (150 mm as it ships) at either end; a part already slower (a bridge, a hook) keeps its own
(`slow_bends`, before the hooks). Keep pressure advance at 0 in vase mode (printers.md): it doesn't stop
that pull, and above 0 it marks the wall.

`Slow-down into slow parts` (mm/s², 0: at once) eases the line down into every slower part (a
corner, a hook, a bridge) at its own rate, as `Speed-up after slow parts` eases it back up after,
in steps: 8 on each move between the slowest it's allowed and its own speed. Where two slow parts
are too close for the full speed, it gets only as fast as it can and eases down again. Slow-down
at 0: EasyGCode's way, down at once and up in steps. Both 0 (as it ships): both at once. `Speed-up after slow parts` (mm/s², 0: at once) ramps back up after a hook or a bridge
(EasyCAD also ramps the way back into the wall after a hook's slow tip, which EasyGCode doesn't).

## Brim

Rings round the first turn, outermost first, each from the front's middle. `Extrusion` is on top of
the printer's multiplier: EasyGCode's brim multiplier replaced it, so its 125 % at a multiplier of
1.1 is 113.64 % here.

## As it ships, and checked against EasyGCode

The defaults are the owner's first EasyGCode file (500 × 32 × 610 mm, corner 16, 4 mm layers, a
6 mm line, 27 mm hooks at 0.13/cm², seed 10, pockets 85/45 mm at layer 7 blending over 65 layers),
its speeds as flows (F550 → 188.5 mm³/s on the wall, F70 → 24 on the hooks, F20 → 6.86 on the
bridges, F1700 → 198.8 on the brim). The template carries the owner's printer settings for it
(a `#~ printer` line, applied when it opens: temperatures 205/195/190 °C, bed 70 °C, pressure
advance 0, purge 6500, fan 100 %, multiplier 1.1, the origin at X500 Y200, max flow 260 mm³/s: the
brim printed at about 250).

Against EasyGCode's G-code for the owner's two files (28 Nov):
- the plain layers: command for command (the last digit of E aside), ramp turn included;
- the pockets: the same moves; the blend layers within 0.33 mm (EasyGCode resamples them to 400
  points round, cutting the Béziers' curve; EasyCAD keeps every point);
- the bridges: the same 218 moves slow; the blend's slow parts by position (a move whose middle
  leans more), 90 % of EasyGCode's length, in the same places;
- the hooks: the same staple (out, along, back, its own bead and feeds); their places differ only
  because the area is now the front's flat stretch, not a share of the perimeter round the seam.

Not taken over (obsolete, the owner's call): other shapes, the weave pattern, a single hanger, the
hanger's SVG export, the spikes' length variation, dwell and arced way out, a second tilt near the
bed, the fan only on the bumps, the filleted bottom, a flat top, the material's weight and price
(the Print tab shows the weight).

Tests: `crates/core/src/coat_hanger_tests.rs`.

## Rendering

The Render view shows it as it hangs: turned over (180°, the hooks still to the front), in front
of a wall touching its back, lit by the room (it has no bulb). These are the project's own render
defaults (`docs/rendering.md`, "A project's own defaults"); any can be changed in the Render tab.
