# Folding sheets: a plan

*Research and plan, 6 Dec 2026. **Nothing here is built yet.** It's written for the owner. Claims
about the owner's Grasshopper file come from decoding it (`fold compiler.gh`). **[inference]**
marks something I worked out without testing it. The fold stool's own references haven't arrived
yet, so this plan doesn't depend on its shape.*

## 1. The idea, as I understand it

Design a part the way you would in SolidWorks sheet metal: a flat sheet of some thickness, with bends
(angle, radius) and flanges. EasyCAD then **unfolds** it to the flat pattern, fills the flat
pattern with printed lines, and prints it flat on the bed. **Along every bend line the sheet is
printed thinner** (less extrusion, lower Z), so that when you reheat it, it bends there and nowhere
else. Later: several pieces that join together (the fold stool first, then things that connect
to each other).

Three rules hold throughout:
- the sheet's thickness snaps to whole layers;
- its flat size snaps to whole line widths;
- each bend's zone comes from the bend itself (angle, radius, thickness), not from a hand-drawn width.

## 2. What the Grasshopper file does (read back)

The file has two halves: a **flat sheet with a thinned bend**, and the owner's **G-code cluster**
(Ginger G1 pellets, or filament).

**The sheet** (sliders as saved):
1. Size 100 mm, line width 6 mm. Lines = round(100 / 6) = 17, so the sheet **snaps to 17 × 6 =
   102 mm**. This is the snap the plan keeps.
2. 17 parallel lines, 102 mm long and 6 mm apart. Every other line is flipped and they're joined
   into one **serpentine**. Each line is divided into 100 points, so Z can change along it.
3. **4 layers of 1.5 mm** (a 6 mm sheet), turned **0° / 90° / 0° / 90°** (a cross-hatch) and lifted
   one layer each.
   - Worth checking: the turn is about the world origin, and the sheet starts at (102, 102), so
     the 90° layers may land beside the 0° ones rather than on top. Maybe it was set up
     differently when you printed it.
4. **The bend line** is a curve picked in Rhino (from the SolidWorks export). The file only holds a
   link to it, not the curve. It is trimmed to the sheet's box.
5. For every point: its distance to the bend line goes through a Graph Mapper (a Bezier from (0, 1)
   to (1, 0); "smoothness" 0.1, so almost a straight line). The output range is 0 to 0.75. The
   input range is the *smallest to largest distance on the whole sheet*. So the thinning is 75 % at
   the bend line and fades to 0 % at the farthest corner. **As I read it, this makes a wedge across
   the whole sheet, not a local bend zone** [inference]. A bigger sheet would get a gentler hinge.
6. Each point's **Z becomes Z × (1 − N)**: every layer is lowered by the same fraction there, so
   the bottom stays flat on the bed and a groove opens on the top side. Each point's **layer height
   for the extrusion is 1.5 × (1 − N)**, so the bead under the groove is thinner too. (The points
   are coloured by it for the preview.)
7. **The G-code cluster**: E per move = length × (h·(w − h) + π·h²/4) × multiplier. That's EasyGCode's
   bead, the same model EasyCAD uses. Filament mode × 0.4157 (mm³ → mm of 1.75 filament), pellets
   in mm³. Also a brim, a wall ramp, the Ginger start and end blocks (zones, purge, saved mesh), and
   a constant feedrate of 1000 mm/min.
   - EasyCAD already does all of this for the Ginger G1, except the constant feedrate. In EasyCAD
     the flow (mm³/s) is constant, so the thin hinge prints faster, not with less flow per second.

**What's already in EasyCAD that this reuses** [inference: none of it tried on a sheet yet]:
- `distance(curve)` and `fade(…)` (the bend zone as a field);
- `move(curve, z: field)` (lower Z point by point);
- `bead(path, width, layer)` with fields (each move extruded for its own layer height);
- `skip(path, where)` (travel across a zone instead of printing);
- `toolpath(…, layered: true)`, several `print` parts and the Ginger G1 printer with its checks.

The **bend stool** template already has a "bend zone". It makes it differently: its lines spread
apart near the bend, instead of getting thinner.

**What's missing**:
- a fill of any outline with back-and-forth lines (the serpentine); `fill` and `infill` are on the
  language's planned list (§6.2);
- the sheet itself (faces, bends, fold and unfold);
- the folded 3D view;
- joining pieces;
- DXF import.

## 3. Sheet-metal maths that carries over

From SolidWorks' help ([K-factor](https://help.solidworks.com/2022/English/SolidWorks/sldworks/c_K_Factor.htm),
[bend allowance and deduction](https://help.solidworks.com/2021/english/solidworks/sldworks/c_Bend_Allowance_and_Bend_Deduction.htm)):
- **K-factor** K = t / T: where the neutral sheet lies (it neither stretches nor shrinks), as a share
  of the thickness T from the inside face.
- **Bend allowance** BA = π · (R + K·T) · A / 180. R is the inside radius and A the bend angle in
  degrees. BA is the neutral sheet's arc length: **the width of flat sheet the bend uses up.**
- **Flat length** = flange A + flange B + BA (or the bend deduction, measured from the virtual sharp).
- Rule of thumb ([GoEngineer](https://www.goengineer.com/blog/solidworks-sheet-metal-bend-calculations-explained)):
  K ≈ 0.25 when R < T, ≈ 0.5 when R > 2T. A **bend table** per material replaces it when measured.

For a printed sheet [inference]:
- **The bend zone's width is the bend allowance.** You give the angle and the inside radius; the
  zone is BA wide, centred on the bend line in the flat pattern. Heating softens only that strip,
  and it becomes the arc.
- T in the formula is the **hinge** thickness, not the sheet's. K for reheated PETG/PLA is unknown:
  start at 0.5 and measure it with a test print (fold a strip, measure both flanges). Then keep it
  per material, as a small bend table.

## 4. Printing the hinge: four ways

| Way | How | For | Against |
|---|---|---|---|
| **Squash** (the GH file) | every layer thinner over the zone, Z lowered, less extrusion | one smooth groove, as tested in GH | very thin beads under the groove (75 % off 1.5 mm is 0.375 mm under a 6 mm bead) |
| **Drop layers** | the top layers stop at the zone's edge and travel across (`skip`) | every bead is a normal bead; the hinge is exactly k layers thick | a stepped groove; more travels |
| **Spread** (the bend stool) | lines farther apart in the zone | already built (`leg_rings`) | only for lines along the bend |
| **Perforate** | gaps in the lines across the zone | thin plastic without thin beads | weaker, visible |

Things to try in test prints:
- **Groove side.** The groove is on the top (the bed side is flat). Routed aluminium composite panels
  fold with the V-groove inside the fold [inference: by analogy]. Test both ways.
- **Line direction.** Lines that cross the bend carry the bend along their length. Lines along it
  get bent across their welds and can split. The GH cross-hatch does both.
- **Shrinking when reheated.** Printing stretches the plastic along each line, and above Tg it
  shrinks back along the line. Studies on PLA measure large strains: up to ~23 %, depending on
  speed and temperature ([PMC8747351](https://pmc.ncbi.nlm.nih.gov/articles/PMC8747351),
  [Thermorph, CMU](https://www.hcii.cmu.edu/project/thermorph-flat-3d-printed-materials-self-fold-when-heated)
  is built on it). So heat only the strip: a heat gun or a strip heater, not an oven. Turning
  0°/90° every layer balances the shrinking. Thinner hinges also heat faster and bend more easily
  ([UT Austin, 2014](https://utw10945.utweb.utexas.edu/sites/default/files/2014-008-Nussbaum.pdf)).

## 5. Snapping

- **Thickness** = layers × layer height. You set a thickness; it snaps to whole layers, and the
  layer height stays inside the nozzle's range (Ginger: about half the nozzle, [printers.md](printers.md)).
  Or set layers and layer height directly, as the GH file does.
- **Flat size** snaps to whole lines across the raster. With a 0°/90° cross-hatch that means both
  directions. You design the folded size (as in SolidWorks: flange lengths); EasyCAD unfolds it,
  rounds the flat pattern to whole lines, and shows the real folded size after rounding (as the
  bend stool's "Diameter (snaps to whole rings)").
- **The hinge** is a whole number of layers when you drop layers. When you squash, the thinnest
  bead keeps a minimum layer height.
- **Bend lines against the raster**: with lines along a bend, put the bend centre on a line's
  centre (or between two lines) so every bend prints alike.
- **Outline**: an optional perimeter loop, its centre half a line in from the edge, so the edge is
  one clean bead and the raster ends against it.

## 6. How it fits EasyCAD

The rules from `CLAUDE.md` decide the shape:
- **The recipe text is the source of truth**: bends are lines in the recipe, their angles are
  settings.
- **General steps, not per-project code**: a sheet is a value that any recipe can build.
- **The engine writes the G-code**, with the usual checks.

**A new value: `sheet`.** It holds:
- faces, as flat polygons in the flat pattern;
- bends, each joining two faces along a line, with an angle, an inside radius and a K;
- the thickness.

It works like a hinge tree: folding turns each face about its bend line, starting from a base face.

Steps (names to be settled; each one general):
- `sheet(outline, thickness, k)`: a base flange from any closed curve.
- `bend(sheet, line, angle, radius, k)`: a sketched bend across a face. You draw a line; the face
  splits there and folds by `angle`.
  - This is the main step for a fold stool cut from one sheet.
- `flange(sheet, edge, length, angle, radius)`: an edge flange. Picking an edge by number in text
  is awkward, so "the edge nearest a point" or "the edge facing a direction" is probably better.
- `fold(sheet, amount)`: the folded part as surfaces (`amount` 0..1, to animate the fold). For the
  3D view, STL, and STEP through `thicken`.
- `flat(sheet)`: the flat pattern's outline, the bend lines and the zone edges, for the Plan.
- `bend_zones(sheet)`: a field, 1 on each bend line fading to 0 at its zone's edge (BA wide). For
  `move` / `bead` / `skip`: the hinge in any of the ways in §4.
- `hatch(outline, width, angle, perimeter)`: back-and-forth lines filling any closed outline (holes
  included), snapped to the line width, one serpentine where the outline allows. This is the
  planned `fill`, useful well beyond sheets (floors, lids, solid layers).

The hinge then takes two or three recipe lines. For example (sketch of the language, not final):
```
s     = sheet(rectangle(400, 300), thickness: layers * layer) |> bend(line(point(-200, 0), point(200, 0)), angle: 90, radius: 10)
zone  = bend_zones(s)
lines = flatten([for k in series(0, 1, layers): hatch(flat(s), line, angle: 90 * mod(k, 2)) |> move(z: k * layer * (1 - thin * zone))])
path  = toolpath(lines, width: line, layer: layer, flow: flow, layered: true) |> bead(layer: layer * (1 - thin * zone))
show fold(s, 1)
print path
```
(The `for` is only to show the idea. The language has no loops; it would be list replication, as
in its other examples.)

**In the app:**
- the Plan shows the flat pattern with bend lines and zones;
- the 3D view shows the folded part, with a fold slider from 0 to 100 %;
- the settings window lists each bend's angle and radius, the thickness (snapping) and the hinge way;
- several pieces are several parts (`print` lines, one G-code file each), placed together in the
  3D view as an assembly (`place`).

**Joining pieces later:**
- tabs and slots cut from the flat pattern (`skip` makes clean holes);
- overlapping flanges with holes for bolts or rivets;
- finger joints along an edge;
- several small parts nested on the 1000 × 1000 mm bed.

**Who builds what** ([working-together.md](working-together.md)):
- the steps, the sheet value and the views are the general manager's (engine, language, app);
- the fold stool template and its test prints are the recipe developer's.

## 7. Plan, smallest first

| # | Stage | Unlocks | Size |
|---|---|---|---|
| 0 | **The GH file as a recipe, today's steps**: a rectangle, a serpentine built from points, straight bend lines given as settings, squash by `distance` + `fade` + `move` + `bead`, and a local zone of set width (not the whole-sheet wedge) | prints the same thing as GH, in EasyCAD; checks the fields-on-a-sheet idea | S |
| 1 | **`hatch`** (any outline, holes, angle per layer, perimeter, snapping) and **drop-layer hinges** (`skip`); bend lines as straight lines in the recipe | any flat outline with any bend lines: the GH workflow without Rhino or SolidWorks | M |
| 2 | **Test prints**: hinge way × groove side × thinning × line direction; measure K | the numbers the rest needs; a small bend table for the owner's material | prints |
| 3 | **`sheet`, `bend`, `fold`, `flat`, `bend_zones`**: design folded, print flat; the folded 3D view and the fold slider; folded-size snapping | "SolidWorks sheet metal" for one piece: the fold stool | L |
| 4 | **`flange`, reliefs at corners, several pieces**, tabs and slots, the assembly, bed nesting | things that connect | L |
| 5 | **DXF in and out** (SolidWorks flat patterns with a bend-line layer; laser-cut templates) | old designs come over | M |

Stages 0 and 1 already replace the GH script. Stage 3 is where folding moves into EasyCAD.

## 8. Open questions for the owner

1. The fold stool's references: photos, a sketch, the SolidWorks part or DXF, the sizes. Only the
   `.gh` arrived.
2. Printer and material for the sheets: the Ginger G1 with pellets (as the GH file is set), which
   nozzle and plastic?
3. What printed and folded already: which thinning worked, which side the groove was on, did it
   crack or warp?
4. How do you reheat: heat gun, strip heater, oven, hot water?
5. How exact must the folded sizes be? This decides how much the K-factor calibration matters.
