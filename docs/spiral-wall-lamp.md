# Spiral wall lamp

A wall lamp printed flat on the Ginger G1 in one piece and heat-bent afterwards
(`web/templates/spiral-wall-lamp.easycad`, from Bruno's sketch of 9 Dec 2026). Made from
existing steps only.

## The part

Along the strip (+X), as printed:

1. **Screw ring**: one bead round the wall screw's hole (one round hole).
2. **Bend zone 1**: plain strip, two lines wide, no marking.
3. **Socket ring**: two beads round the socket's hole. The inner one carries the **thread**,
   which grows up from it: the Lampshade's throat, a vase-mode `helix` whose layer height is the
   thread's pitch, its inner face on the socket's thread (E27 Ø40 × 2.5 mm, E14 Ø28 × 2 mm, or a
   custom thread). The socket screws straight into it.
4. **Bend zone 2**: plain strip, two lines wide.
5. **Shade**: a flat disc, a `spiral` with its turns one line apart (no gaps: the material is
   clear), its end turned to face the strip, then one closing turn whose outer edge is the
   shade's circle. A spiral's outermost turn steps out a line in a turn, so the closing turn's
   bead (`bead`, a field of the distance from the centre) is two lines wide where it starts and
   narrows to one line as it comes round: no gap inside it, a true circle outside.

Bent 90° at each zone, the screw ring lies flat on the wall, the arm stands out with the socket's
axis upright, and the shade hangs parallel to the wall in front of the bulb.

## One line

Each flat layer is one continuous line (Bruno's route, 9 Dec 2026):

- out of the shade's centre in the spiral, round the closing turn;
- along the strip's upper line to the socket, **once round its hole** (the thread's ring), out a
  line and **half round over the top**, on along the upper line;
- round the screw's hole, back along the lower line;
- **half round the socket underneath**, a line out, back to the shade's edge.

The next layer is the same line run backwards (`flip`), with the shade's spiral mirrored so it
turns the other way: it starts where the last layer ended and ends in the shade's centre, where
the layer after starts. The only breaks: the nozzle steps straight up a layer between layers, and
the thread starts on its own after the flat part.

Two lines in the strip because the socket's hole needs four half rings (two rings) and each pass
of the strip gives one, except the first, which gives three. Three lines would leave a half ring
over on one side.

Where the strip's lines meet the socket's outer ring there are two pinholes about 2 mm across,
and the screw's hole is pulled into a slight teardrop on the strip's side.

Default (E27, PETG, 5 mm nozzle: 6 mm line, 2.5 mm layers, two flat layers, 15 mm of thread):
about 424 × 243 mm, ~252 cm³ (~320 g of PETG), ~35 min at 120 mm³/s.

## Settings

Shade diameter; socket (E27, E14, custom thread), fit, thread height, steady first turn; screw
hole diameter; the two bend zones' lengths and how far the strip runs into the shade's edge; flat
layers and layer height; line width, flow, part fan, chord tolerance.

## Open

- A test print: the thread's fit on a real socket at 6 mm line on the Ginger, how the clear PETG
  shade looks with the two crossed spirals, and how the bend zones take heat-bending.
- One screw lets the lamp turn on the wall; a second hole may be wanted.
- The strip is 12 mm wide at the default line: stiff enough to carry the shade? Add layers if not.
