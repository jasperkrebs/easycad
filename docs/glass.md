# Champagne glass

*5 Dec 2026, the owner's: a glass whose outside is a straight cylinder, with the Petal's wings
inside it shaping the glass. Built as the Petal is: one engine step, a template, an editor in its
settings window. For the Bambu P1S.*

Every layer is the Petal's wing-zone layer, with the wings reaching all the way round: their inner
rings close into the glass's wall, and its inside follows a curve you draw from the bed to the
top. Between the cylinder and the wings it's open at both ends, as the Petal is; the glass's
bottom is a flat spiral on the bed inside the inner ring.

The Flute (220 mm tall, 70 mm across, 0.45 mm lines, 0.2 mm layers): 1,100 layers, about 60 g of
PLA and a little over 2 hours at 6 mm³/s, about 200,000 points at the draft resolution.

## Editor

In the glass's settings window the inside (`profile`) is drawn in section, not as a table
(`web/js/glass.js`, given to the settings window as its `custom` editor, on the Petal's handle
canvas from `web/js/petal.js`). It edits exactly the recipe's setting, so the recipe text stays
the source of truth; every other setting is the usual row.

- **The inside** on both sides inside the cylinder, from the bed to the top: radius against
  height 0..1, through handles (a monotone cubic, never overshooting; corners as the Petal's).
  Drag a handle (the ends keep their height), double-click to add or remove one, shift-click or
  **Corner ⟷ smooth** for a corner; **+ handle**, **− handle**; a selected handle has its own Ø
  and height.
- **The bottom spiral** (grey), the drink above it (filled) and its volume.
- **Red** where the inside moves in or out more than half a line a layer: there the inner ring
  hangs off the one below (the Petal's "wings step more than half a line a layer").
- **Presets** for a 70 mm cylinder, scaled to the one set: Flute, Tulip, Coupe, Straight.

## The glass

Printed upright, the bottom on the bed (`petal_glass`, `crates/core/src/glass.rs`).

- **Each layer is one line**, the Petal's: the outer wall round, every point at its angle's
  height (a vase spiral, no seam), the first turn starting on the bed. At each of the two entries
  the line turns in through the Petal's slot (two lines side by side, rounded off the wall),
  runs out along the middle ring to one tip, round onto the inner ring and along it past the slot
  to the other tip, round onto the middle ring, back to the slot and out.
- **The wings reach all the way round:** each tip runs past the next one's by the overlap
  (0.25 mm by default, at most a line), so the beads fuse. Where two tips meet the wall is a
  waist about 0.6 mm thick, with a small notch on each face (0.45 mm lines, 0.25 mm overlap).
- **The inner ring's inside is the drawn inside**, at every layer; the middle ring a line
  outside it. Closer to the wall than the two rings and the wall allow, it's pushed in, with a
  warning.
- **The bottom:** the first layers (`bottom`, 1.2 mm) also get a flat spiral filling the inner
  ring, once round its edge and in to the middle, joined to the line by a travel.
- **Resolution:** draft (the default: arcs straying at most 0.1 mm from the circle, at most 5 mm
  long, quick to view and tune) or fine (0.03 mm, 2 mm): choose fine for the print. While a
  handle moves, the view's arcs are coarser still.
- **Checks:** the inside pushed in; the inside moving more than half a line a layer.
- **Export:** the glass's inside as a STEP surface.

On the **Bambu P1S** it prints with the P1P's profile (`Bambu P1P 0.4`): the same 256 mm bed,
motion and start and end blocks. A printed glass isn't food-safe as it is: the drink gets between
the layers.

## Open

- A test print: whether the tips' fused waist holds liquid, and how the wings look through clear
  plastic.
- More entries, or the Petal's neck gap and wing gaps, if wanted (two entries, no gaps for now).
