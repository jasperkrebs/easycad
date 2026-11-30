# Coil

*30 Nov 2026. The owner's coil lamps: a vase printed as one continuous spiral (no seam), with a
band of layers printed to bond weakly, so they come apart by hand after printing and the coil
opens like a slinky. Two lamps to test first: an uplight whose trumpet head tips over, and a
pendant hanging in a U from both ends with a light in each end.*

Three pieces:

- **The Coil Sketcher** (`web/coil-sketcher/index.html`, served at `…/coil-sketcher/`): designs the
  lamp and shows how it settles under its own weight. Built as a Claude artifact and moved in as
  one self-contained HTML file, like the Thread Lampshade Sketcher ([sketcher.md](sketcher.md)).
  It draws, simulates and exports; **Save for EasyCAD** writes a Coil project to print.
- **The Coil template** (`web/templates/coil.easycad`): prints a design.
- **The Coil adhesion test** (`web/templates/coil-adhesion-test.easycad`): the test prints that
  find the settings for the weak band.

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
  itself (axial stiffness per turn 4·G·J/(π·D³), J of the bead's rectangle), opening about where
  they still touch the turn below, or lifting apart. The shape is the static equilibrium of the
  springs, the weight, the lights, the cords or fittings and the floor, found by a preconditioned
  L-BFGS on the joints' openings. The material is one effective stiffness E, fitted from a photo
  of a test print (**Material from your test print**).
- **Readouts and warnings:** tip angle, sag, cord pulls and lean, the fittings' loads and bending
  moments, opening per layer, the widest gap, balance on the base, overhangs.
- **Files:** settings (`.json`), the toolpath as printed (CSV: x, y, z, released), the opened shape
  (OBJ curve), and **Save for EasyCAD** (a Coil project, only when served with the app).

What the physics showed so far (to be checked on prints): an uplight's head stands upright or
falls far (it can't rest half way: the turns pivot on their edge, like a stack of coins); the
pendant's sag depends mostly on the bead (a 5 × 2.5 mm bead at Ø225 stretches to the floor, an
8 × 4 mm one hangs in a U); rigid fittings hold the ends straight, but their spacing has to match
the U the coil makes by itself.

## The Coil template

One continuous spiral (`spiralize` through one circle per layer), so there is no seam:

- **Shape:** `inside` and `outside` tables `[height 0..1, radius to the bead's middle]`, read with
  smooth curves (corners from the sketcher print smooth); each turn's circle has their average
  radius and is shifted toward the wider side, in the direction `bend_dir`.
- **Release:** between `release_from` and `release_to` the layers bond weakly two ways at once,
  easing in and out over a layer: `lift` (the nozzle `release_lift` higher, the same bead) and
  `adjust` (`release_extrusion` of the plastic). **Switch early** moves the band down by that much
  path, for the pellet extruder's lag.
- **Print:** layer height, line width, flow, steady start (pellets); the Ginger G1.

The sketcher's **Save for EasyCAD** fills `height`, `inside`, `outside`, `bend_dir`,
`release_from`, `release_to`, `layer` and `line`; the release lift and extrusion come from the
adhesion test.

## The adhesion test

A vase-mode cylinder, the same spiral:

- **Ladder:** a bonded base, then test bands each lifting more and extruding less than the one
  below (`lift_first` + k·`lift_step`, `extrusion_first` − k·`extrusion_step`), with bonded bands
  between. Find the band that prints cleanly, stands, and separates by hand without tearing.
- **Switch:** weak on the +Y half of every turn over a section: how sharp the change is, how far
  early to switch.
- **Tall:** one long weak section: does it stay standing while it prints?

Then measure an opened section (does it spring back or stay; its bend under its own weight) and
fit the material in the sketcher.

## Tests

`crates/core/src/coil_tests.rs`: the coil is one spiral with no step between turns and reaches its
height; the band prints 0.6 mm higher with 85 % of the plastic and nothing else changes; a wider
side shifts the circles toward it; the ladder lifts each band by its own amount and leaves the
bands between alone; every test mode prints; the sketcher only sets settings the template has.

## Open

- A Coil project's corners print smooth (the template's `graph` has none).
- The sketcher's physics is a model: the stiffness, how a released layer behaves (springs back or
  stays) and the weak band's settings all come from the test prints.
- The lamp parts (the rigid fittings, the lights' housings) aren't printed here.
