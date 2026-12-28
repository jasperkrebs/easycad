# Coil

*30 Nov 2026. The owner's coil lamps: a vase printed as one continuous spiral (no seam), with a
band of layers printed to bond weakly, so they come apart by hand after printing and the coil
opens like a slinky. Two lamps to test first: an uplight whose trumpet head tips over, and a
pendant hanging in a U from both ends with a light in each end.*

Two pieces:

- **The Coil Sketcher** (`web/coil-sketcher/index.html`, served at `…/coil-sketcher/`): designs the
  lamp and shows how it settles under its own weight. Built as a Claude artifact and moved in as
  one self-contained HTML file, like the Thread Lampshade Sketcher ([sketcher.md](sketcher.md)).
  It draws, simulates and exports; **Save for EasyCAD** writes a Coil project to print.
- **The Coil project** (`web/templates/coil.easycad`): the sketcher inside EasyCAD. Its settings
  window draws the shape and the band with handles and shows how the coil settles; it prints the
  lamp, or one of the adhesion tests that find the settings for the weak band (`piece`).

## The sketcher

- **Lamp types:** uplight (the stem stands, the head is released and tips when pushed past its
  balance point) and pendant (both ends hang from cords that swing, or from rigid fittings that
  hold them straight down or angled in). Presets: slender uplight and its variations, trumpet,
  pendant (two cords, stiff bead).
- **Shape as printed:** a profile editor with handles (as the Petal's); the two sides (inside and
  outside of the bend) can be shaped separately. Each turn stays a circle: its size is the sides'
  average, its centre leans toward the wider side. Overhangs past the limit are red, side by side.
- **Release:** a band (drag its edges in the editor) printed to bond weakly; no fused hinge by
  default (an option, not expected to print).
- **Light:** one in each end (their weight counts), inside the coil at a height, or free in the
  room; turns near a light glow.
- **Physics:** each group of turns is a rigid ring; released turns are coil springs of the bead
  itself (axial stiffness per turn 4·G·J/(π·D³), J of the bead's rectangle, and since 26 Dec 2026 a
  coil spring's own bending stiffness, 1/(π·r·(1/GJ + 1/EI)) per turn), opening about where
  they still touch the turn below, or lifting apart. The shape is the static equilibrium of the
  springs, the weight, the lights, the cords or fittings and the floor, found by a preconditioned
  L-BFGS on the joints' openings. (Held rigid at both ends: Newton's method in
  the ends' plane, `planarE` in `coil-physics.js`; hung from the middle, the same for each half with
  its end free, the whole tilted until its weight is under the cord, `middleModel`.) The material is one effective stiffness E, fitted from a photo
  of a test print (**Material from your test print**).
- **Readouts and warnings:** tip angle, sag, cord pulls and lean, the fittings' loads and bending
  moments, opening per layer, the widest gap, balance on the base, overhangs.
- **Files:** settings (`.json`), the toolpath as printed (CSV: x, y, z, released), the opened shape
  (OBJ curve), and **Save for EasyCAD** (a Coil project, only when served with the app).

What the physics showed so far (to be checked on prints): an uplight's head stands upright or
falls far (the turns pivot on their edge, like a stack of coins; near the stiffness where it would
spring back up it does rest part way, as print 36 would with its head hanging free); the
pendant's sag depends mostly on the bead (a 5 × 2.5 mm bead at Ø225 stretches to the floor, an
8 × 4 mm one hangs in a U); rigid fittings hold the ends straight, but their spacing has to match
the U the coil makes by itself. Hung from the middle with nothing along the inside, no bead tried
(4 × 7 to 6 × 9 mm, Ø81–140) fans to 90° without stretching: few turns barely open, more hang like
a spring. With a cord along the inside 7 turns a side do it (Ø140, 4 × 7 mm, 60 g in each end).
Turns can also slide past each other, which the model leaves out, so a real one hangs a little lower.

## The Coil template

One continuous spiral (`spiralize` through one circle per layer), so there is no seam:

- **Shape:** `inside` and `outside` tables `[height 0..1, radius to the bead's middle]`, read with
  `table_graph`: a row is smooth, a corner (`[u, r, 1]`, also what the sketcher's sharp handles
  save as) or has its own tangents (`[u, r, 2, slope in, slope out, arm in, arm out]`, slopes in
  mm of radius per whole height); each turn's circle has their average radius and is shifted
  toward the wider side, in the direction `bend_dir`.
- **Release, by time** (the lamp, since 13 Dec 2026): `released` is a list of sections
  `[from, to]` in mm from the bed, any number. Every turn takes `turn_bonded` seconds outside
  them and `turn_released` inside, blended over a layer where a section starts and ends: the
  owner's G1 tests (prints 23 and 31, 11–13 Dec) bonded at 68–76 s a turn and opened at 135–151 s,
  the layer below cooler when the next one lands. The speed follows the shape's width (a turn is
  2π r of the bead's cross-section, the engine's w·h less the rounded sides), so a wide part
  doesn't slow down and slip by itself. The flow setting is the most it may go: where a bonded
  turn is too wide to print in its time at that flow, it takes as long as the flow needs, and the
  recipe warns ("too wide for the flow"). `bond_to` and `slip_from` (seconds) are only for the
  prediction: the editor colours each height bonds (up to `bond_to`), slips (from `slip_from`) or
  unsure between, and warns when released turns are set faster than `slip_from`. Defaults 60/140
  s, bonds up to 80, slips from 130: to be fitted per bead and printer (print 31's base opened at
  68 s, so the bond also depends on more than time). **Switch early** moves each change down by
  that much path, for the pellet extruder's lag. The lift and less plastic (`release_lift`,
  `release_extrusion`, the lamp's release before 13 Dec) are now only the switch and tall tests'.
  The lamp's bottom (or flat ring) runs at the flow its first bonded turn takes (the stem's turn
  in `turn_bonded` seconds, never past `flow`), not at `flow` itself: at 200 the bottom of print
  37 made the big motor skip (13 Dec). The tests' bottoms run at `flow`.
- **Bumps** (`bumps`, 0: none; `bump_depth`, `bump_above`): on one bonded turn under the lowest
  released section, that many bumps on the inside, so a tight cord running inside the lamp lies
  between two of them and holds the direction the head is folded in (lift the head, turn, let it
  down). The turn runs seam to seam and is the last one ending at or below the section's bottom, or
  `bump_above` turns lower. At each bump the line gets wider by the depth and swings in by half of
  it (`adjust` and `nudge`), so the outside stays smooth; the nozzle goes slower by as much, so the
  flow never pulses (a pellet extruder couldn't follow). That turn takes longer: about a fifth for
  3 mm on a 5 × 9 line. It warns when the line would fill the gaps between the bumps. Not printed yet.
- **Print:** layer height, line width, flow; the Ginger G1.
- **Start:** the brim (`brim`, `brim_lines`, `brim_width`, `brim_layer`, `brim_flow`,
  `brim_extrusion`; each 0 is the wall's own, the layer the first layer's), the engine's `brim`
  step: rings round the first turn, printed first, so the pellet extruder gets going on them. On
  by default, 4 lines. **First layer** (`start`): a **flat ring**
  (default), one full turn on the bed `first_h` thick at `first_extrusion`, then the spiral, its
  opening turn climbing a layer onto the ring while the plastic ramps up at an even speed: the whole first layer at the right height and full plastic, which a pellet
  extruder's lag needs; or a **ramp**, the opening turn climbing from the bed with the plastic
  ramping up (with steady start, the extruder at full flow and the nozzle faster where the bead
  is thin).
- **Speed (first band)** and **… slower each band** (`speed_first`, `speed_step`, ladder): band k at
  `speed_first − k · speed_step` of the wall's speed, the same bead, so each turn takes longer and
  the layer below has cooled longer when the next one lands: a weaker bond without changing the
  wall's shape (the owner's idea, 11 Dec, after lifted bands went thin and leaned in). The flow
  goes with the speed. The base and the layers between bands at the wall's own speed; below 10 %
  warns.
- **Wall start: plastic at least** (`start_min`): the wall's opening turn climbs off the bottom
  (or the flat ring, or the bed) from nothing to a layer, its plastic with it, so its thin start
  is where the owner's PLA tests let go (11 Dec). At 50 % it lays at least half a bead there,
  then the climb's own share once that's more. 0: as before. Not with a steady start (that keeps
  the extruder at full flow and hurries the nozzle instead).
- **Bottom** (`bottom`, any piece): that many layers of flat spiral under the wall (the first
  `first_h` thick at `first_extrusion`, the rest a layer each), each from the middle out to the
  first turn's own circle and ending on its seam, so the wall's opening turn climbs onto the
  bottom's outermost ring as onto the flat ring (which the bottom replaces). It makes a test a
  usable cup and gives the bed a bigger foot. 0: open, as before.
- **Fillet** (`fillet`, with a bottom): the bottom ends that far inside the wall and curves up into
  it along a quarter circle, one line from the middle to the top, every turn a whole bead at the
  stem's flow (the wall start's share isn't used). In whole layers up: it takes the place of the
  wall's lowest ones, with as many turns as it needs so each lies about a bead from the last. About
  half a line (3 mm for a 6 mm line) is one turn: a small step. 0: the square edge, as before.

- **Physics** (`mount`, `stiffness`, `density`; standing: `push`, `ballast`; hanging from cords
  (`hang`): `cord_spacing`, `cord_length`; from two rigid ends (`hang rigid`): `end_distance`, from
  middle to middle, and `fit_angle`, both ends turned in by the same angle (0 straight down, 90
  facing each other); from one cord in the middle (`hang middle`): `cord_at`, where along the printed
  height it holds the coil's top edge, and `inner_cord`, a cord along the bend's inside that keeps
  those edges together, so the released turns fan instead of stretching; all three: `hang_height`,
  `light_weight` (each end's), `light_depth`): only for the settings window's preview, never in the G-code.

The sketcher's **Save for EasyCAD** fills `height`, `inside`, `outside`, `bend_dir`,
`released` (its one band as one section), `layer`, `line` and the physics settings; the seconds
per turn come from the adhesion tests.

## Editors

The Coil's settings window (`web/js/coil.js`, its shape drawn with the shared
`web/js/profile-editor.js`, which the Fruit bowl uses too; wired in like the Petal's, `custom` in
`renderSettings`) edits the same settings as the plain rows, so the recipe stays the source of
truth:

- **Shape:** both sides on one canvas, inside of the bend on the right, drawn with the engine's own
  curve and the bead's width, walls leaning more than 55° from upright in red.
  - **View:** stretched sideways by default (the radius fills the width; **True shape** for the
    real proportions); zoom with the wheel or two fingers (to ×30), drag the empty canvas to pan
    when zoomed in, **Fit** to see it all.
  - **Handles:** drag one (snapped to 0.5 mm radius and 1 mm height, 0.1 and 0.25 mm from ×4;
    its height between its neighbours, the ends stay at the ends); double-click to add or remove
    one; **+ handle**, **− handle**; the selected handle's radius, height and kind.
  - **Kinds:** **Smooth** (a circle: the curve never overshoots it), **Corner** (a diamond: each
    side straight for its neighbour) or **Tangents** (a square, with two arms: drag an arm's end
    to turn the tangent and to make it longer, fuller, or shorter, tighter; **Split the arms** to
    turn each on its own, a corner with curved sides; **Tangent** sets the angle from upright in
    degrees, outward positive). Turning a handle into tangents keeps the curve as it was.
  - The sides linked (one drag moves both) or shaped separately; the stem's outside Ø (every
    handle at the bottom radius).
  - The released sections are shaded over it: drag an edge, or (not zoomed) a section itself; add
    or remove sections in the **Released sections** table.
  - The bead is coloured by each height's turn time, as the template prints it (`turnTimes` in
    `coil.js`): text colour where it bonds, amber where unsure, blue where it slips, with a
    legend; the bottom line gives the turn times and the flows they take, bonded and released, or,
    where turns meant to bond take too long, how long and the flow that would do.
- **Physics,** under **Mount**: the coil as it settles once released, in the sections as drawn
  (whether the print would really bond and slip there is what the colours above say), side on
  across the bend (or in the cords' plane), fused turns grey and released ones blue, with the floor or the cord(s); its
  readouts (tip and whether it stands, on one end or, as an arch, on both, the widest gap, the weight; hanging: how far below the
  cords, the ends' tilt, the cords' pulls or the fittings' loads; from the middle: how far each end turns
  down from level, whether the lamp hangs level, its width and height). It runs in the page a few
  milliseconds a frame, keeping its pose when a setting changes; **Settle again** starts it over
  from the push. The model is the sketcher's, moved to `web/js/coil-physics.js` (shared by both),
  reading the shape through the engine's smooth curve.

## The adhesion tests

**Grid** (`piece` = grid test): the ladder's rows (base, rows, each row's height, bonded between),
every layer of each row further from the one below, from `lift_from` (bottom row) to `lift_to`
(top row) — the rows' lift adds up, so the bonded layers above a row carry it on — and each turn
split into `parts` equal parts round it, part by part from `plastic_from` to `plastic_to`. Part 0
starts at +X and they follow the way the spiral runs (counter-clockwise seen from above). One print
tries every pair; one part at 100 % is a lift-only ladder, both lifts 0 a plastic-only one. The
**mark**: in the bonded layers (above the first two), 8 mm of 40 % thicker bead (40 % slower, so the flow stays the wall's) where part 0 starts,
so the parts can be told apart after printing. **Switch early** moves the parts back along the path
for a pellet extruder that reacts late. To iterate: narrow both ranges round the pair that peels
cleanly without showing, and print again.

`piece` = ladder, switch or tall test: a vase-mode cylinder, the same spiral, as wide as **Test
cylinder Ø** (`test_d`, its outside; 0: as wide as the lamp's stem, its bottom row):

- **Bands** (ladder and grid) are **Each band's layers** (`band_layers`: exact at any layer height)
  or, at 0, **Each band's height** in mm.
- **Ladder:** a bonded base, then test bands each lifting more and extruding less than the one
  below (every layer of band k `lift_first` + k·`lift_step` further from the one below,
  `extrusion_first` − k·`extrusion_step`), with bonded bands between, carrying the lift on. Find the band that prints cleanly, stands, and separates by hand without tearing.
- **Switch:** with the lamp's `release_lift` and `release_extrusion`, weak on the +Y half of every
  turn over a section: how sharp the change is, how far early to switch. The half is lifted by the
  same amount throughout (a lift growing a layer at a time on half a turn would climb away from
  the other half), so after its first layer only the plastic loosens it.
- **Tall:** with the lamp's band settings, one long weak section: does it stay standing while it prints?

**Fitted, 26 Dec 2026:** E = 2,500 MPa (the default). Print 36 (Ø80, 200 mm, neck released
60–124 mm, beads measured 7 × 4 mm), its head hanging free past a table's edge, rests at about 139°
(measured in a photo, ±3°) and comes back there pushed further or lifted, so friction between the
turns isn't what holds it. The model gives 139° (153° at 2,200, 144° at 2,400, 128° at 2,700). Print
31, hanging, gives about 2,650 (2,300–3,000) from its stretch per turn. Neither was weighed. The
real head hangs about 15 mm lower than the model's: on a flat table it just rests there, where the
model's stays about 10 mm clear. Set the line width to the bead as measured.

Then measure an opened section (does it spring back or stay; its bend under its own weight) and
fit the material in the sketcher.

## Tests

`crates/core/src/coil_tests.rs`: the owner's first PLA test (a 60 mm ladder, a one-layer
bottom, three layers a band, the nozzle 0.5 mm higher each band) is as wide as set, its bands
three turns each 3.0, 3.5 … 6.5 mm over the one below, its bottom a closed spiral on the bed out to
the wall; the coil is one spiral with no step between turns and reaches its
height; the lamp's turns take 60 s bonded and 140 s released whatever their width, in several
sections too, and a turn too wide for the flow takes the flow's time and warns; in the tall test
every layer prints 0.6 mm further from the one below (a turn 3.1 mm above the last instead of
2.5, the top 72 mm higher); a
wider side shifts the circles toward it; the ladder and the grid lift every layer of each band by
its own amount and carry the total on through the bonded bands between; every test prints a cylinder as wide as the stem; the switch test uses the
lamp's band settings; the sketcher only sets settings the template has. `scripts/coil.test.mjs`:
the settings become the physics' own (released in the sections as drawn), each
height's predicted turn time matches the template's, several sections release the same layers
in the physics, the physics uses the engine's curve (corners and tangents
included, against the engine's closed forms), the uplight tips and
still stands, stiffer layers tip less.

## Open

- The sketcher's physics is a model: the stiffness, how a released layer behaves (springs back or
  stays) and the weak band's settings all come from the test prints.
- A soft pendant settles slowly in the settings window (thousands of steps; it says so while it
  settles, and "not settled" past 6000).
- The lamp parts (the rigid fittings, the lights' housings) aren't printed here.
