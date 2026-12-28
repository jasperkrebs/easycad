# Folding sheets

Sheet metal, printed: design a part folded, the way you would in SolidWorks, and EasyCAD works out
the flat pattern, fills it with offset lines and prints it flat, **thinner along every bend**.
Reheat the thin stripes and it folds there.

Two templates use it:
- **Fold stool:** the owner's stool, one sheet, 312 × 312 × 423 mm.
- **Folded sheet:** a base with folds on each side as tables of `[length, angle]`, the start for
  anything new.

## 1. Starting something new

**With settings only: the Folded sheet template.** Each side of the base is a table; each row is a
fold: its flat length and its angle (positive up, negative down, 0 straight on).
- A tray: one row per side, `[72, 90]`.
- A channel with lips: `[72, 90]`, `[24, 90]` right and left, no rows at the back and front.
- A Z-bracket: `[60, 90]`, `[40, -90]` on one side only.

**Tabs** wrap from the back and front onto the walls beside them; **Bolt holes** puts holes through
both layers where they meet.

**With a recipe** (yours or the Chat's), a sheet is a few lines:

```
s = sheet(rectangle(240, 120), 3, line: 6, name: "seat")
  |> flange("seat", ["left", "right"], 90, 180, name: "leg")
  |> flange("leg", "end", 90, 36, round: 12, name: "foot")
shape = fold(s, 1)
```

- **`sheet`** is the flat base: any closed curve, its thickness, the bends' inside radius, the
  K-factor, and the line width everything snaps to.
- **`flange`** goes on a side of a face, by the face's name. A list of sides or a name that several
  faces share makes them all at once: the line with "foot" above makes two feet.
  - On the base: `"right"`, `"back"`, `"left"`, `"front"`, or a direction in degrees.
  - On a flange: `"end"`, `"left"`, `"right"`, seen from its bend with the top side up.
  - A list of angles with a list of lengths folds again and again: `[90, 90], [40, 20]` is a hook.
  - `width`, `align` and `at` place a flange narrower than its side; `before` leaves flat sheet
    ahead of the bend; `round` rounds the end's corners.
- **The bed side is the outside of a bend.** Positive angles fold up, towards the thin groove.
- **`flat(s)`** is the flat pattern, `bend_lines(s)` the bends, **`fold(s, amount)`** the folded
  solids (0 flat, 1 folded, anything between).

## 2. The maths

- A bend uses up **(R + K · T) · angle** of flat sheet (angle in radians): R the inside radius, T
  the thickness, K where the sheet neither stretches nor shrinks, from its inside (0) to its
  outside (1). K is 0.5, as in the stool's drawing, until
  a test print says otherwise.
- A flange's `length` is its flat part, after the bend.
- To lie flush on a face whose near side is D past the edge, bend 90° with `before: D - R`.
- `sheet`'s thickness is the one the folds are worked out for. It can differ from what's printed:
  the stool was drawn 3 mm thick and is printed 5 mm thick (§5).

## 3. Snapping to the line width

Rings fill a strip without gaps or overlaps when it's an even number of lines wide. So:
- a flange's `width` snaps to that by itself when the sheet has a `line`;
- `snap(size, 2 * line)` does the same for the base's own sizes;
- thickness is whole layers: `layers * layer`.

Lengths don't have to snap: the rings close up at a strip's end whatever its length. The stool's
size and strips snap, its height is exact.

## 4. From flat pattern to print

```
t = 5 * hinge(s, thin: 40 %, reach: 12.5)
lines = fill(flat(s), 6) |> subdivide(clamp(nearest(bend_lines(s)) / 4, 0.75, 6))
one = toolpath(move(lines, z: t - 5), width: 6, layer: 5, flow: 197) |> bead(layer: t)
path = fold(one, 1, sheet: s)
```

- **`hinge`** is how thick to print at each place, as a share of the full thickness: `thin` on the
  bend line, back to 1 at `reach` away, evenly thin up to `level`.
- **`fill`** is the offset lines, from the edge in, joined into one line for every separate outline (the
  stool's is 75 m long). Works for any flat outline, holes too.
  - Rings that don't follow on from each other (in a second part past a waist, round a big hole) are
    hooked on: the line steps over to one beside it, goes round it and comes back. No travels.
  - **Bolt holes cost no travels:** the lines part round a small round hole and carry on, like wood
    grain round a knot. They're squeezed there (to 0.55 of their width at the least, usually 0.8)
    and extruded for the width they have, so the sheet stays full and the hole true to size, a
    little pointed along the lines. The line along the sheet's edge stays where it is if it can.
  - Holes up to 10 mm fit anywhere with 6 mm lines, 2 lines from an edge or more. A hole too big
    or too close to an edge, or one that isn't round, gets rings, hooked on to the line.
    `holes: "rings"` does that for every hole.
  - **`across: bend_lines(s)`** takes the lines over the long bends instead of along them (below).
- **Lines across the long bends.** Offset lines follow the nearest edge: along a strip they cross its
  bends, but in the middle of a bend with an edge beside it they run along it, and it folds on the
  joint between two of them. With `across` the lines go up and down over it there, in fingers two
  lines wide, about as far inside the bend as outside.
  - `edge: 4` lines stay whole along the edge beside the fingers. Fewer (by twos) where there's no
    room to turn between them and the bend; beside a narrow lip the fingers turn at the edge itself.
  - Folds in a row (a wall, then a lip) get the same fingers, right over all of them.
  - The zipper's seam goes straight in from between two fingers, at most a line off the middle.
  - How (`across.rs`): slits 0.04 mm wide, two lines apart, are cut out of the outline before it's
    filled, joined along the edge and hung on it by one of them, so the sheet stays one piece. They
    only steer the lines: nothing is left out of the print.
  - Bends aren't crossed where there's no room at all to turn (an edge nearer than a line and a half);
    it says so. If guides ever cost a travel, they're left out.
- **`subdivide`** adds points near the bends, so the nozzle follows the slope.
- `move` lowers the nozzle there and `bead` extrudes for the thinner bead.
- **`fold(path, 1, sheet: s)`** shows the toolpath folded. It's only shown that way: the G-code and
  the Prints view stay flat. Fold it last.
- **Several sheet layers** (`lift` with a list) each take their share of the thinning.

## 5. Joints and several pieces

- `joint: true` on a flange says its end is joined to the face it lies on once folded.
  **`joints(s)`** finds that face and draws a circle there; it warns when the end meets nothing,
  stays more than the thickness away or runs into the face.
- **`joints(s, flat: true, diameter: 8)`** are the same places on the flat pattern, on both layers.
  Give them to `fill` with the outline and they're bolt holes that line up once folded.
- **Several pieces:** a sheet each, a `print` each, set together with
  `place(x:, y:, z:, tilt:, turn:)`. Each prints flat, as its own G-code file.
- `joints` looks within one sheet; between two pieces, the holes are placed by hand for now.

## 6. The Fold stool

Worked out from the owner's SolidWorks files, the Grasshopper definition and the G-code that
printed. The template builds the same stool from its settings and imports nothing.

| | The owner's files | EasyCAD |
|---|---|---|
| Flat pattern | 447,983 mm² | 447,939 mm², outlines at most 0.1 mm apart |
| Bends | 44 | 44, within 0.011 mm |
| The sheet's line | 74,717 mm | 74,725 mm |
| Plastic | 1,790,821 mm³ | the same within 0.03 % |
| Folded | 423 mm high, 319.2 mm across the foot wraps | the same |

The line in that table is with **Lines across the long bends** off, as it printed. On (the default), it's
as long, and the four long bends beside the seat are crossed all the way instead of a third of it. The
smaller 40 always were.

**Tie halfway down** wraps round the next leg as the feet do, as in the flat pattern and the G-code.
On "tab" it's a plain tab, as in the photo and the folded solid: 36 bends.

- **The bends:** 2 mm thick on the line, 5 mm from 12.5 mm away. Up to 30 % extra plastic where the
  bead is thin (from height ÷ width 0.83 down to 0.33), as the Grasshopper definition does.
- **3 mm and 5 mm:** the folds are worked out for a 3 mm sheet and it prints 5 mm thick, so where a
  tab laps onto a leg there's 2 mm less room than the plastic takes. **Thickness the folds are
  worked out for** at 0 uses the printed thickness.
- **The braces** overlap where they cross by 1.6 mm in the drawing (**Space where they cross in the
  middle** is -1.59 mm). At 0 they're flush.
- **Any size:** each tab, brace and wrap takes the room it needs. On a stool too short, or strips too
  wide, the wraps become plain tabs and the tie, then the braces, are left out, with a warning.
- **The bed:** the default is 999 mm corner to corner on the G1's 1000, turned 45°. Anything bigger
  leaves the bed, and the app says so.
- Temperatures and purge are the app's printer settings, not the recipe's. The owner's G-code had
  zones 215/225/235 °C, bed 0, fan 0, purge 500/400/7000, pressure advance 0.2.

## 7. Not there yet

- Test prints: how thin a bend folds best, whether the lines across the long bends fold as well as the
  legs' do, and K for the owner's plastic. K at 0.5 is the drawing's, not measured.
- Bends along a drawn line across a face, corner reliefs, slots.
- Joints between two pieces found by themselves; several pieces laid out on one bed.
- Thinning on the bed side; whole layers left out at a bend instead of thinner ones.
- DXF in and out.
- The STEP export is a solid per panel and per bend (97 for the stool), in flat facets: one body
  with round bends would open better in other CAD.
