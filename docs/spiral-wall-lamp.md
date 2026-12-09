# Spiral wall lamp

A wall lamp printed flat on the Ginger G1 in one piece and heat-bent afterwards
(`web/templates/spiral-wall-lamp.easycad`, from Bruno's sketch of 9 Dec 2026). Made from
existing steps only.

## The part

Along the strip (+X), as printed:

1. **Screw ring**: concentric rings round the wall screw's hole (one round hole).
2. **Bend zone 1**: plain strip, no marking.
3. **Socket ring**: concentric rings round the socket's hole, with the **thread** growing up from
   its innermost ring: the Lampshade's throat, a vase-mode `helix` whose layer height is the
   thread's pitch, its inner face on the socket's thread (E27 Ø40 × 2.5 mm, E14 Ø28 × 2 mm, or a
   custom thread). The socket screws straight into it.
4. **Bend zone 2**: plain strip.
5. **Shade**: a flat disc, a `spiral` with its turns one line apart (no gaps: the material is
   clear), its end turned to face the strip, then one closing turn whose outer edge is the
   shade's circle. A spiral's outermost turn steps out a line in a turn, so the closing turn's
   bead (`bead`, a field of the distance from the centre) is two lines wide where it starts and
   narrows to one line as it comes round: no gap inside it, a true circle outside. Each layer
   after the first is the mirror image of the one below (the spiral turning the other way, to
   diffuse more) with the same circle outside, so no layer hangs over the edge of the one below.

Bent 90° at each zone, the screw ring lies flat on the wall, the arm stands out with the socket's
axis upright, and the shade hangs parallel to the wall in front of the bulb.

## How it prints

Layer by layer: the shade's spiral, the strip (lines along it, back and forth; `skip` makes it
travel over the rings, running `overlap` of a line into the shade's edge and into each ring's
outer bead), the socket's rings, the screw's rings. The two kinds of layer (spiral one way, the
other) are picked with `item([layer_a, layer_b], …)` and lifted a layer each with `move`. Then
the thread, from the top of the flat part.

Default (E27, PETG, 5 mm nozzle: 6 mm line, 2.5 mm layers, two flat layers, 15 mm of thread):
about 460 × 250 mm, 8 layers, ~278 cm³ (~350 g of PETG), ~39 min at 120 mm³/s.

## Settings

Shade diameter; socket (E27, E14, custom thread), fit, thread height, rings round the socket,
steady first turn; screw hole diameter and its rings; strip width and the two bend zones' lengths,
the overlap into the shade and rings; flat layers and layer height; line width, flow, part fan,
chord tolerance.

## Open

- A test print: the thread's fit on a real socket at 6 mm line on the Ginger, how the clear PETG
  shade looks with the two crossed spirals, and how the bend zones take heat-bending.
- One screw lets the lamp turn on the wall; a second hole may be wanted.
