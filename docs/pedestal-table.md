# Pedestal table

*28 Nov 2026: a first version for the owner to click through (the owner's brief).*

A table on one post: the tabletop and the leg are wood, shown in the assembly view but not
printed. Two printed parts join them, each its own G-code file:
- **the foot**, round the leg's bottom, with four arms out from the middle of its sides;
- **the top mount**, round the leg's top, with four arms out from its corners, screwed under the
  tabletop. It prints flat side down and is shown turned over, its flat side against the
  tabletop.

Everything is in mm; the assembly stands on the floor (z 0). The leg runs from the floor to
the tabletop's underside.

## One line in vase mode

Both parts are the same shape, built the same way:
1. **Round the leg.** The loop's middle is half a line width plus the fit out from the leg, so the
   bead touches it.
2. **Out along each arm.** The line leaves the side half a line before the arm's axis and runs
   out. It goes round a ring at the tip and comes back half a line after the axis: two lines side
   by side, one line apart.
3. **The tip ring.** It circles a hole of the set diameter (for a heat-set insert): the ring's
   middle is half a line out from the hole.
4. **The chamfer.** It cuts each turn from the side onto the arm that many mm back along both, for
   a stronger root. At 0 the arms leave square.

The loop is printed as one spiral (`spiralize`), from a flat start on the bed.

## Arms lower at the tips

Each part has a height at the leg and a height at the arms' tips. The layer count is whole layers
to the height at the leg (the layer height snaps). Each layer is then thinner along the arm,
straight down from the leg's layer height to the tip's, reached at the tip ring. The tip ring
itself is level.

Each move is extruded for its own layer height, so a thinner layer gets less plastic and, at
the set flow, a faster move. The part rises flat from the bed and leans more the higher it goes.

## Layer by layer, a short climb at the seam

Each part is one continuous line, but not a spiral climbing all the way round: every layer runs
level, and the line climbs to the next only over `Climb to the next layer over` (90 mm as it
ships) after the seam, along an S-curve (it leaves and arrives level), its moves cut finely
there (`spiralize(seam_ramp: …)`). The top closes the same way: after the last climb the line
runs level on the top layer, and the closing stretch only covers the climb, its plastic fading
out over the ramp as the climb under it faded in (not a whole extra turn). The seam can sit anywhere round each part's loop (`Foot's
seam`, `Top mount's seam`, a share of the loop from its start, the front arm's root). 0 mm: the
old spiral, a layer a whole turn.

## The leg's corners

The leg is square-cornered wood, so the foot's line can't round its corners; a sharp 90° turn
drags the bead in across the corner. `Bulb round each corner` (8 mm as it ships; 0: a sharp
turn) turns the line round a drop outside each corner instead, the same both ways round:
- **The round end:** a circle of that radius through the corner, its middle on the diagonal,
  the line going round its outside.
- **The fillets:** one from each side into the round end, tangent to both (`Fillets into the
  bulb`, a share of its radius, 100 % as it ships).

No sharp turn, and the line never crosses itself. The corner itself is left rounded (the bead
doesn't fill it), but both faces still lie flat on the wood, and the screws hold it.

Where an arm's corner (`Corner where the arms leave the leg`, chamfer or fillet) and a bulb's
fillet would run into each other on a side (a short side, the tube open wide), both shrink
together, keeping their sizes to each other, until they meet on the side, tangent to it: one
smooth curve from the arm into the bulb. As the tube opens and closes up the height this
changes layer by layer, so the bulbs are only smaller where they have to be, and always the
same on both sides of a corner. Only when the round end alone reaches the arm's line does a
warning say they don't fit.

The bulbs stay at the leg's height (not an arm's), and the tube leaves them alone. The top
mount has no such corners: its line leaves the sides before the leg's corners, onto the arms.

## Tip holes

Each tip's hole (`Tip hole`, for a heat-set insert or a screw) is drilled from the flat side:
under the foot (feet screwed in from the floor) and against the tabletop for the top mount. So
it needs to go only so deep: `Tip hole depth from the flat side` (20 mm on the foot and 15 on the top mount as it ships, its own for
each part). From there it closes smoothly (an S-curve) until the top of the tip, where the ring
has become a solid round end (the lines out and back joined by a half circle). `Tip hole all
the way through` keeps it open to the top (to drill the tabletop from below too).

Each layer's ring is redrawn round the same middle at its own size, its ends always half a line
either side of the arm's axis, where the lines out and back meet it.

`Fillet where the lines meet the tip ring` (8 mm as it ships; 0: a sharp corner, about 62°) rounds that
corner: its corner point K sits on the line where the tangent from it to the ring is the fillet's
size long, and the fillet runs from that far before K on the line to where the tangent touches the
ring (a quadratic Bézier through K, 12 pieces, tangent to both). Redrawn each layer for that
layer's ring; as the hole closes into a round end the corner flattens and so does the fillet.

## Height curves

The top along each arm follows a curve drawn in the settings (a list setting shown as a graph):
from the leg (0) to the tip ring (1) along the arm, from the leg's height (0) to the tip's (1).
`[[0, 0], [1, 1]]` is a straight slope; a point near the start makes it drop fast and flatten.
The engine reads it exactly as the graph draws it (`graph(…, smooth: true, level: false)`, the
editor's curve). The top mount has its own, or uses the foot's (`Height along the arm as the
foot's`, off as it ships). Each line out and back in carries 47 points along it, so the curve
(and the tube) can bend it.

## The foot's hollow arms

The foot's arms open into a tube, stiffer against twisting than a flat strip. The two lines of
each arm move apart, each to its own side:
- **How far:** up to `Widest across an arm` (outside, 49 mm as it ships), times the tube curve
  at that height (as it ships: closed for the bottom tenth, 1 half way, closed again from nine
  tenths up; the lines touch on the bed and at the top).
- **Along the arm:** fully open up to `Full tube along the arm until` (25 % as it ships), then closing
  smoothly (an S-curve) into the tip ring.
- **At the leg:** the line runs along the leg's face out to the tube, then turns straight out
  along it, as if the face and the tube were joined: their edge curves up the height with the
  tube. A corner (a 15 mm fillet as it ships; 0: square) runs along that edge, the same size all the way up,
  from that far before it on the face to as far out along the tube: a chamfer (straight across)
  or a fillet (`Corner shape`: a curve tangent to the face and the arm's line, a quadratic Bézier
  round the corner it cuts, 12 pieces). The top mount has the same choice. Where the tube (and its
  chamfer) opens a face over a screw hole, a warning says so; as it ships the faces with two
  screws (half way up, where the tube is widest) are the front and back, further from the arm.

Each layer sits at the same share of the way up on every line of the wall, so the layers run
smoothly along the arms. They come closer at the heights where the tube leans most (its widest
part, fully open, on the lowest arm): layer × (1 − pace × (lean / pivot)^steep × (1 − cos lean)),
the other templates' rule and defaults (`Closer layers on overhangs` 86 %, `Steep curve` 0.85,
`Steep curve pivot` 73°). The first version sliced the foot with `contour(…, across: true)`, which
paces every line on its own; where the tube closed, neighbouring lines got different spacings and
the layers zigzagged (the owner's screenshots, 30 Nov).

## The top mount's arms

The tips sit on the corners of a square, so the tabletop's holes (their own diameter) line up.
Half the square's side is the loop's mean half-size plus the arm length ÷ √2: each arm is that
long under a square leg. Under a longer leg, each arm leans a little off 45° and is a little
longer, so the square stays a square.

## Screws into the leg

The holes go through the walls into the leg. Their diameter is a setting, and so is how far in
they sit from each face's edges. Two opposite faces get four holes (the face's corners, set in).
The other two get two holes, half way up, as far in from the sides (`Four holes on` picks which
faces). Screws from neighbouring faces never meet in the leg's corners.

The line doesn't print through a hole. The new `skip` step travels straight across it at the
printer's travel speed, cut where it crosses the hole's edge, and starts printing again right
there. A 5 mm hole in 3 mm layers is crossed by two layers.

## Exports

Every file is in the assembly's coordinates (the floor at z 0, the leg's middle at the origin).
Import them together into Rhino and they line up:
- `pedestal-table-wood.step`: the leg, the tabletop and its holes as solid pins, as separate
  solids. Subtract the pins from the tabletop for its holes; the engine has no Boolean yet.
- `pedestal-table-foot.stl` and `pedestal-table-mount.stl`: each printed part as its beads (the
  new `beads` step), the top mount turned over under the tabletop. These are meshes: a part's
  beads are far more triangles than a STEP file can carry (about 300 000 for the foot).
- `pedestal-table.stl`: everything as one mesh.

The G-code files still print each part flat on the bed.

## Checks

The template warns about anything that doesn't fit:
- arms too short for their chamfer and tip ring;
- a foot and top mount taller than the leg;
- tabletop holes off its edge;
- screw holes that don't fit on the faces.

## Open

The defaults are the owner's own table (their project file pd2, 4 Dec 2026), with 8 mm bulbs
round the leg's corners added; not yet printed:
- leg: 118 × 100 mm, a 1 mm fit;
- foot: 100 mm at the leg, 85 at the tips, 275 mm arms, its own drawn height curve;
- top mount: 65 and 50 mm, 200 mm arms, its own height curve;
- 8 mm insert holes (20 mm deep in the foot, 15 in the top mount), 8 mm fillets at the tips,
  15 mm fillets where the arms leave the leg, 9 mm tabletop holes;
- 10 mm screw holes, 18 mm in (20 in the owner's file, where the tube opened a face over them);
- printing: 3 mm layers, a 6 mm line, 250 mm³/s, the seam's climb over 90 mm.

The tests measure the earlier defaults (a 110 × 95 leg, plain arms), set in their `base()`.

Tests: `crates/core/src/pedestal_table_tests.rs`.
