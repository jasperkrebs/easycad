# Champagne glass

*5 Dec 2026, the owner's: a glass whose outside is a straight cylinder, the drink held inside it,
so the cylinder carries the shape of the glass within. Built the way the Petal is: one engine
step that prints it as one line a layer, a template, and an editor in its settings window. For
the Bambu P1S.*

The **Champagne glass** template is a straight cylinder with a glass inside it: the bowl holds the
drink, the stem runs down to the foot. Both are a second wall inside the cylinder, held to it by
ribs, with air pockets between. A filled block was the first idea: on the P1S with a 0.4 mm
nozzle the Flute is then about 840 g and 7 km of line, far past a toolpath's million points.
As the Petal prints its shade and wings as one line, the glass is a wall, ribs and a band: the
Flute is about 80 g, 805 m of line, 480,000 points and 3 hours at 6 mm³/s.

## Editor

In the glass's settings window the inside (`profile`) is drawn in section, not as a table
(`web/js/glass.js`, given to the settings window as its `custom` editor, on the Petal's handle
canvas from `web/js/petal.js`). It edits exactly the recipe's setting, so the recipe text stays
the source of truth; every other setting is the usual row.

- **The inside** on both sides inside the cylinder: the drink's surface in the bowl, the stem's
  outside below it, as radius against height 0..1, through handles (a monotone cubic, never
  overshooting; corners as the Petal's). Drag a handle (the ends keep their height), double-click
  to add or remove one, shift-click or **Corner ⟷ smooth** for a corner; **+ handle**,
  **− handle**; a selected handle has its own Ø and height.
- **Bands:** the solid foot and the solid under the rim (grey), the bowl's start (dashed), the
  drink above the bowl's floor (filled), and its volume to the brim.
- **Red** where the inside leans more than the max overhang: there the glass's rings hang off
  the ones below.
- **Presets** for a 70 mm cylinder, scaled to the one set: Flute, Tulip, Coupe, Tumbler. They
  set where the bowl starts too.

## The glass

Printed upright, the foot on the bed.

- **Each layer is one line** (`double_wall`, `crates/core/src/glass.rs`): the outer wall round,
  every point at its angle's height, so the outside is a vase spiral with no seam. At each rib the
  line turns in along the rib's one side, runs one way along the band to the sector's edge, back
  across the whole sector on the band's inner ring, along the band to the rib's other side and
  out to the wall. A rib is two lines; the band (the glass's wall) is two rings, the inner one on
  the inside's surface plus half a line. Each wing prints flat at its rib's height, so it is
  exactly a layer above the one below; neighbouring wings meet at the sector's edge a fraction
  of a layer apart.
- **Under the rim** the pockets close: the band grows outward at the max overhang until, the
  `rim` below the top, the layers are solid. More rings then serpentine across their sector (an
  even number, each as wide as its share of the band, never wider than a line).
- **Flat spirals** for what the line can't do, each joined to it by a travel: the **foot** (a disc
  from the centre out to the outer wall, ending where the line starts), the **bowl's floor** and,
  if solid, the **stem** where it's thin (at most a quarter of the cylinder's radius; wider, it's a
  tube as the bowl is) (a disc inside the band, printed inward after the line, so the small
  middle has the whole layer to cool before the next).
- **Resolution:** draft (the default: arcs straying at most 0.1 mm from the circle, at most 5 mm
  long, quick to view and tune) or fine (0.03 mm, 2 mm): choose fine for the print. While a
  handle moves, the view's arcs are coarser still.
- **The inside is kept** a line from the axis and the band, a pocket and the wall from the
  outside: closer, it's pushed in, with a warning.
- **Checks:** the bowl above the rim (an error); the inside pushed in; the inside leaning past
  the max overhang; sectors on the stem under four lines wide (too many ribs for a thin stem).
- **Export:** the block as an STL (`revolve` of its outline: the cylinder and the cavity), for a
  slicer or a render.

On the **Bambu P1S** it prints with the P1P's profile (`Bambu P1P 0.4`): the same 256 mm bed,
motion and start and end blocks. A printed glass isn't food-safe as it is: the drink gets between
the layers.

## Open

- A test print: whether the two-line band holds liquid, the ribs' look through clear plastic,
  the pockets closing under the rim.
- An outside that isn't straight (the step's outer wall is a cylinder).
- Overhang compensation by layer height on the inside, as the Lampshade's.
