# The Ampersand logo: one continuous line, woven where it crosses

*5 Dec 2026. The owner's animation of the ampersand logo: one thick stroke, the pen's later
passes lying over its earlier ones where it crosses itself. Wanted: the same logo as a real
print, line width and layer height as settings, a wide line, and **one continuous move, no
travel: that's the whole idea**.*

## The problem

- **Nothing in mid-air.** Every bead needs the layer under it, or the bed.
- **Nothing printed twice.** Every layer the line passes each crossing twice. Two full beads
  there would make the crossing grow two layers a pass and the nozzle would plough into it.
- **No travel, no stops.** The extruder (a pellet screw on the G1) runs the whole time.
- **The crossings should still read as over and under**, as in the logo.

## The idea

1. **Back and forth.** The line runs along the stroke, a layer a pass. Over the last `turn`
   (two lines) before each end it climbs to the next layer, then turns back on itself.
2. **Crossings are shared.** In each pass, the first passage to reach a crossing dips and lays
   `share` (half) of the layer. The second runs across at full height and lays the rest on top.
   The dip covers only where the other passage's bead covers it (centres within half a line),
   so the dipped part is exactly what the other lays over.
3. **The roles swap every pass**, because the direction does. The two strands interlace layer
   by layer: both run unbroken through every crossing, and each holds the other. The last pass
   runs forward from the stroke's start, so the passage drawn later ends on top (`top`).
4. **Fill to the nozzle.** Every move extrudes what's empty under it: the space between what's
   been laid (a height map of the passes so far, cells an eighth of a line) and the nozzle,
   across the bead's width. Each move's share is averaged over five moves, which keeps the
   plastic and removes the cells' jitter. Beads come out thinner over a crossing and thicker
   where a climb leaves room; nothing is laid twice, and whatever one pass leaves short the next
   fills. Beads stay between a quarter and two layers. For a line's length after each turn,
   where the line goes back over its own fresh bead with nothing to fill, they stay at 70 %:
   a little extra on the ends. The print's first line, on the bed, is a full bead.

```
 one pass, at a crossing            the next pass (the other way)
   first to arrive: dips ½            the other passage now arrives first
   second: runs across on top         and dips; the first runs across on top
        ║                                  ║
   ═════╬═════   ← upper half: second  ════╬════   ← upper half: the other one
   ─────╫─────   ← lower half: first   ────╫────
```

## In the engine

- `weave(curve, line, layer, height, share, turn, top, output)` in `crates/core/src/weave.rs`.
  It takes any flat stroke, open or closed (a logo, a knot, a signature).
- Crossings: samples within a line of each other but more than two lines apart along the
  stroke. A bend can't do that: a chord under a line spans at most π/2 lines of arc. Close pairs
  next to each other are one crossing.
- The passes come out as curves, each starting where the last ended and carrying its moves'
  beads. `toolpath(…, layered: true)` joins them without a travel and counts each as a layer,
  for the G-code's layer comments and the fan after the first.
- The bead simulation takes the fresh bead a turn goes back over for its own and reads the turn
  as hanging. The template tests leave out the two bead widths after a turn (`after_turn`).

## The template

**Ampersand logo** (`web/templates/logo.easycad`, Ginger G1):
- **Logo:** the stroke, traced from the animation's 100 frames, as a table. Any one-stroke
  drawing can be pasted in, in drawing order. Also its height outside to outside (150 mm), and
  smoothing through the points (Catmull-Rom) or straight between them.
- **Weave:** wall height (15 mm: six passes), which passage ends on top (later), how much of a
  layer the first passage at a crossing lays (50 %), and the climb before each end (0: two lines).
- **Print:** line width (8 mm: the 5 mm nozzle squeezed wide), layer height (2.5 mm), flow
  (200 mm³/s). At a set flow, thinner beads move faster.
- Warning: a bend tighter than half a line (its inside fills in: a bigger logo or a thinner line).

## Still open

- Not printed yet. Worth watching: the turns (the nozzle reverses on its fresh bead), and the
  crossings, where the beads are half a layer, the speed at a set flow doubles and the screw
  keeps turning.
- A stroke bolder than one bead (the animation's line is a third of the logo's height): several
  beads side by side, or a wider nozzle.
