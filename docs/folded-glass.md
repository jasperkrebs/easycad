# Folded champagne glass

The owner's "rose" (first written with the claude.ai connector), made a template
(`web/templates/folded-champagne-glass.easycad`). One continuous vase spiral on the P1P with a
0.8 nozzle (a 2 mm line). As the glass narrows to its stem, its wall turns out at a slot in the
front and wings run back along the outside, all the way round:
- the first double fold gives three rings;
- then the outer ring folds the same way, giving five.

The glass wall itself closes into the stem. How far the wings run is worked out from the radius,
so every layer keeps about the same length (`target`), and so the same cooling time.

## How a layer is drawn

Each layer is a dense circle (400 points), every point moved by fields:
- Its angle round the circle becomes `k`, 0..200 along half the line; the other half mirrors it
  across the front.
- The pieces in `k`: the wall, into the first wing, along it, round its tip, back, into the second
  wing, along it, round its tip, back and across the front.
- Every turn is a half circle, its radius half a ring spacing, so each piece leaves in the
  direction the last arrived and there are no corners:
  - at the slot (bulging to the front, the two sides just touching there, so the glass stays
    closed);
  - at each wing's tip (as far round as the wing has grown, at most to where the two tips meet at
    the back).
- Then the layer is resampled evenly along its length (`points`), so the spiral climbs the same
  everywhere. The connector's version kept points on pieces that had shrunk to nothing, so the
  line climbed on the spot there: the stair-steps at the slot.

How much fold a layer needs is the length missing to `target`. It goes to the first fold, then
the second. Each fold:
1. opens out (its rings' spacing on an S-curve, `ease1`/`ease2`);
2. then its wings grow, their length eased in over the first `fade` of the way (q²/2f, then
   straight on), so the tips rise out of the slot in a curve, not a point.

## Settings

- **Air between the wings** (`gap`): spaces the rings of the folds. The glass wall and its weld at
  the slot stay closed.
- With air, the layer length runs out sooner, so the second fold may not be there.
- A layer length too short for both folds to close round the stem is raised to what they need
  (`full`).

## Tests

`the_folded_champagne_glass_is_one_smooth_line` (`templates_tests.rs`):
- no climbing on the spot;
- every sharp turn (only where a fold is born or dies) sticks out less than 0.2 mm;
- in the stem, the rings are `press × line + gap` apart.

Open: a print with the rounded turns and some air between the wings.
