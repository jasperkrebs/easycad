# EasyCAD roadmap

**Where we are (14 Nov 2026):** EasyCAD is live and in daily use at
https://jasperkrebs.github.io/easycad/, for the owner's own prints on the Ginger G1 (pellets) and
the Bambu P1P. Work follows what the prints and the owner need, not a phase plan. Two agents build
it ([working-together.md](working-together.md)): **general-manager** (the app and its
architecture) and **recipe-developer** (templates and projects). How it got here: the dev log
archives ([October](devlog-2026-10.md), [November 1–14](devlog-2026-11.md)).

## What it does today

- **Recipes** (`.easycad`): a project is a small text file (settings and steps) that reopens
  with its settings window; templates for every EasyGCode project (spiral disc, thread
  connector, lampshade, bend stool, vessel) plus the salt & pepper shaker, the **Lamp** (shades
  that screw into each other, and shades in between that tween one into another, log spiral shades round the bulb as
  Poul Henningsen's, walls past 90° along the surface for the robot,
  [lamp-builder.md](lamp-builder.md)) and the **Stacking pendant** (a hanging lamp of shades that
  screw into each other, one of them printed as often as it takes,
  [stacking-pendant.md](stacking-pendant.md)) and the **Petal** (the
  Thread Lampshade Sketcher's pendant, printable; it opens the sketcher's settings files,
  [petal.md](petal.md)) and the **Ampersand logo** (the logo drawn in one stroke, printed as one
  continuous line, its crossings interlaced, [logo.md](logo.md)) and the **Champagne glass** (the Petal's wings closed into a glass inside a
  straight cylinder, [glass.md](glass.md)) and the **Fruit bowl** (a footed bowl in one line, its
  nearly flat dish printed with overhang compensation, [fruit-bowl.md](fruit-bowl.md)) and the **Spaghetti bowl** (half a globe,
  clean circles inside and loose loops outside, [spaghetti-bowl.md](spaghetti-bowl.md)) and the **Nutcracker** (a cap and a key that screws
  into it, flattening into a handle, [nutcracker.md](nutcracker.md)) and the **Coat hanger**
  (EasyGCode's, simpler: hooks on the front, two hanging pockets, [coat-hanger.md](coat-hanger.md))
  and the **Pedestal table** (a printed foot and top mount joining a wooden top and post, shown
  assembled, [pedestal-table.md](pedestal-table.md)).
- **Folding sheets** ([folding-sheets.md](folding-sheets.md)): sheet metal, printed. A part is
  designed folded, prints flat filled with offset lines, thinner along the bends, and folds up when
  they're reheated; the views show it folded, by any amount. Templates: the **Fold stool** (the
  owner's, from one sheet) and the **Folded sheet** (a table of folds per side, to start from).
- **G-code** for the G1 and the P1P with EasyGCode's start/end blocks; the EasyGCode projects
  golden-tested command for command; speeds as volumetric flow; bed, height and heater checks.
- **A robot program** (KUKA KRL) for the SPHR handover's KR50 pellet cell, the nozzle along the
  wall (`tilt`), with the handover's start and end ([printers.md](printers.md)).
- **The views:** shape, toolpath, both, the **Plan** (a cut through the axis: tap a part, its
  marks lead to their settings, add and remove shades; its **light**: the bulb's rays through the
  shades, direct and after each wall; the **cordless kit** in the base, with whether it fits,
  [lamp-builder.md](lamp-builder.md)), the **Prints** overview (each part on its
  own bed); colour modes, beads at their real size or simulated, the nozzle upright or along the
  wall, playback, the lamp taken apart, PNG export. In the Lamp and the Lampshade, a section's
  mark carries its **pattern** switch ([patterns.md](patterns.md)).
- **Exports:** G-code per part (on the P1P also as a `.gcode.3mf` for Bambu Connect,
  [printers.md](printers.md)), STL, **STEP** (exact faces for shapes of revolution).
- **The AI** (Chat tab): Claude with the owner's key behind a password proxy, writing and editing
  recipes; when no combination of steps can do it, it files a feature request that a Claude Code
  run builds ([feature-requests.md](feature-requests.md)).

## Decisions that stand

| Question | Decision |
|---|---|
| Stack | Rust engine compiled to WebAssembly + plain HTML/JS app (no framework, no bundler); phone-first; a PWA. |
| Projects | Own text format, `.easycad`: the recipe is the single source of truth; every change (slider, agent, printer) is an edit to it. |
| Making things | General steps, not one generator per project: a new project is a recipe; a new step only when no combination of steps can do it. |
| Printers | Ginger G1 (Klipper, pellets) and Bambu P1P, EasyGCode's proven start/end G-code; the KUKA KR50 of the SPHR handover, its program's start and end ([printers.md](printers.md)). |
| G-code safety | The basics (start/end blocks, extrusion, flow, the vase spirals) golden-tested against EasyGCode; the owner's approved prints (`fixtures/prints/`) keep their exact G-code; new steps are tested for what they do, not against EasyGCode (23 Nov 2026). |
| Speeds | Always volumetric flow (mm³/s). |
| AI | Optional: tuning, exports and printing never need it. The owner's own key, never on the site ([api-key.md](api-key.md)). |
| Hosting | Public repo (all rights reserved, not open source), GitHub Pages, deployed from `main`. |
| In the app | Settings, results, warnings and errors only; explanations live in the docs. |

## Open

What's known to be missing or rough, by owner. When something here is done, delete it (and say
so in the dev log); when something new comes up, add it here, not only in the dev log.

### The app (general-manager)

- **Agents outside the app** ([agents.md](agents.md)): the connector is untried on the owner's
  Windows laptop and graphics card. The claude.ai connector (`cloud-connector/`) needs Workers
  Paid and is untried on Cloudflare; the Mac server ([mac-server.md](mac-server.md)) is
  untried on a Mac.
- **Scaled test prints** ([printers.md](printers.md#test-prints-at-a-smaller-scale)): not yet
  printed; first a G1 project at 1:10 on the P1P.
- **STEP export:** lofts are written as triangles, not B-spline faces.
- **The lamp in the views:** the 3D view doesn't refit when the lamp comes apart (Fit does); the
  3D view doesn't highlight the shade selected in the Plan; while taking it apart each step takes
  the same time (a long thread spins faster), and turning shades aren't checked against the others.
- **The Plan:** a selected tube offers four pairs of add buttons (crowded on a phone until zoomed);
  add buttons check the new shade's straight start, not its body (a shade that runs into another
  shows red once added).
- **The Plan's light:** a sketch in the section (2D): a wall is its centre line, the light
  passing a part is its custom colour, how solid it is and its plastic's roughness (no thickness);
  the fall-off with distance stands in for the third dimension. The render's light is still a
  ball at the bulb's middle (a long tube's glow is longer).
- **Prints overview:** its colours follow the assembly's height, not each print's.
- **Playback:** the progress slider steps by points, not by time.
- **A first-turn helper:** the closed end's disc works out `vase_revolve`'s first turn in the recipe
  (as the brim does); a step that gives a toolpath's first point would remove the copy.
- **The agent:** not tried on the Lamp yet; still to do: the chat box as a command line, skills,
  a test set of real requests.
- **The Render view** ([rendering.md](rendering.md)): the denoiser needs WebGPU (elsewhere a
  lighter smoothing) and softens fine detail on tiny, few-sample pictures; the light off uses a built-in sky, not your own environment (HDRI); the
  room's surfaces are in the picture, not a light-and-shadow layer over a transparent background;
  the picture takes the view's shape; the first render after preparing builds the BVH on the page
  (it blocks while it runs; a worker would not); the hidden faces between turns don't tint the
  light crossing them (a thin film: the tint is from the beads' own depth); the 3D view and Plan
  show the project as it prints, the render as it hangs. The holder and bulb sizes want checking
  against datasheets.
- **Folding sheets** ([folding-sheets.md](folding-sheets.md#7-not-there-yet)): bends along a line
  drawn across a face, corner reliefs, slots; joints found between two pieces; several pieces laid
  out on one bed; whole layers left out at a bend; DXF in and out; the STEP export as one
  body with round bends.
- **Two tests fail on `main`** (27 Dec, in a cloud session): `scripts/request-test.cjs` (the chat
  never shows "Send to be built" for the stand-in's proposal) and `scripts/render-test.cjs` (the
  picture isn't held through a drag; perhaps only on a software GPU).
- **Code health:** `viewport.js` (1,400 lines) and `app.js` (1,600) want splitting.
- **The robot (KUKA KR50):** not yet run on the controller (it must compile: `C_SPL` between
  SPLINE blocks, 1000 segments a block); reach and joint limits are checked in the writer
  (it rolls the tool and eases the tilt to keep them); collisions are a script
  (`scripts/robot-check.py`, on the handover's model), not in the app; the screw calibration (30
  per mm³/s) is from the handover's numbers, not measured; no travels or machine events on the
  robot; the print time estimate doesn't know the robot's speed cap. A lamp wall past 90° (along
  the surface) hasn't been printed on it: the nozzle tilts at most 60°.

### Recipes and projects (recipe-developer)

- **Overhang tuning** (tests 1–8, 14–23 Nov; the Bambu with a 0.8 mm nozzle, E14 (2 mm pitch),
  5 mm line, flow 15): the overhang settings only, layer-height compensation. **Every turn keeps
  the same plastic** (even layer lines); the compensation is only how close the turns sit, so the
  plastic squeezes. Never extrude less on overhangs. **Test 8 (86 %, steep 0.85, pivot 73)
  printed very well and is every template's default since 23 Nov** (Lampshade, Lamp, Thread
  pendant, Nutcracker; the vessel's and the shaker's pace). On the way: test 5 (85 %, steep 0.8,
  pivot 70) overflowed at 74°; test 6 (80 %, 0.8, 76) left the top turns too loose; test 7 (86 %,
  0.7, 76) was almost there, the last 3–4 turns slightly too far apart. Next: other prints,
  nozzles or flows against test 8; change one thing at a time.
- **The bell in-out** changes to the shade's layer and line at once at the throat (it has no
  fillet there): ease it over its first curve.
- **The Lampshade and the Lamp's shade** are two copies of the same steps; a change to one has to
  go to the other (or the Lampshade becomes a one-part Lamp).
- **Lamp:** `along` has a fixed range (it could follow the section's length); parts can't be
  renamed; a hanging lamp is the plan turned over; very thin shade layers (under ~0.4 mm, heavily
  squeezed) can stop with an error; `shade_layer`/`shade_line` have no Plan marks. The cordless
  kit is a preview: its base is a shade of your own, and the kit's layout is from the shop's text.
- **Marks** (tap in the Plan, jump to the setting): only the Lamp and the Lampshade have them.
- **Ready to use** (from the app, 15 Nov): `when … and …`, so the wings' settings can hang off
  the shape and each other; `toolpath(…, layers: n)` for the wings' layer count; a group of its
  own for the wings (the smoke test no longer lists every group). The bend stool's primer lines
  still count as layers (the stool shows 14 for 11): mark them `aid(…)` and they won't.
- **Wings:** check the tips' pace (½ line a layer) in a print; "same layer length" with deep
  outside wings flares hard (outside 200 %: 23 → 144 mm over the fade-out), maybe cap it; tips on
  a narrowing top still overhang a little.
- **Petal** ([petal.md](petal.md)): a test print on E27; measure an E14
  barrel; maybe a pace for the wing rings (half a line a layer) instead of the max overhang; the
  floor lamp, linear pendant and screw part if wanted; Plan marks.
- **Folded champagne glass** ([folded-glass.md](folded-glass.md)): a test print on the P1P (0.8 nozzle) with the
  rounded turns, and one with some air between the wings.
- **Champagne glass** ([glass.md](glass.md)): a test print on the P1S (do the fused wing tips
  hold liquid, the wings through clear plastic).
- **Spaghetti bowl** ([spaghetti-bowl.md](spaghetti-bowl.md)): test prints on the G1 of both
  outsides (drawn loops, falling plastic).
- **Fruit bowl** ([fruit-bowl.md](fruit-bowl.md)): a test print on the G1: how flat the dish can
  go (compensation, fan, flow; surface slicing).
- **Nutcracker** ([nutcracker.md](nutcracker.md)): printed (24 Nov) and done, in recycled PETG
  with a 3 mm nozzle on the G1 (the owner's notes: [printers.md](printers.md), "What the owner's
  prints taught"). Not reached: the thread's fit between the cap and the key; walls inconsistent
  above the first few layers, probably heat building up.
- **Patterns** on the Lamp's and the Lampshade's sections ([patterns.md](patterns.md)): a test
  print (how deep a wave the layers hold, rails against woven); more patterns than the sine
  wave; on near-flat parts the wave pushes along the wall rather than out of it.
- **Coat hanger** ([coat-hanger.md](coat-hanger.md)): a template since 28 Nov, checked against
  EasyGCode's G-code for the owner's two files; to print (the new enclosure against warping).
  Once one prints well, it becomes an approved print.
- **Pedestal table** ([pedestal-table.md](pedestal-table.md)): a first version since 28 Nov for
  the owner to click through; the defaults (heights, arm lengths, holes) are guesses to print and
  correct.
- **Fold stool and Folded sheet** ([folding-sheets.md](folding-sheets.md)): a test print from
  EasyCAD on the G1; the bends' thickness and reach, and the K-factor, measured on a folded strip;
  lines across the long bends against lines along them.
- **Tube with wings** ([tube-with-wings.md](tube-with-wings.md)), in the Lampshade and the Lamp:
  print it (the crease where a wing starts; "same layer length" within 4 %).
- **Overhang compensation: layer height only.** The owner uses only "layer height"; width
  compensation is no longer kept up (it stays where EasyGCode's golden tests need it, unchanged).
- **Tube with wings, STEP:** its shown wall (`wall`) is the plain tube, so its STEP export has no
  wings; show (and export) a surface with the wings if one is wanted.
- **Not printed yet:** two shades screwed together; a closed shade.

## Later, when wanted

- **Bead width from the layer below** (TOOLPATHS' "Auto Width"): use the bead simulation
  (`easycad_core::deposit`) while printing, so each move's extrusion fits the gap it actually
  has. Needs the simulation in the toolpath steps, a hand-checked fixture, and a cap on how far
  extrusion may move from the plan.
- **Robot-arm printing, more:** other arms (ABB RAPID, G-code with tool axes); reach checks in
  the engine (see Open, the robot).
- **Send to the printer** (Klipper/Moonraker; Bambu LAN later), probably through a small desktop
  helper.
- A project library on the device; presets. (List settings of points have a graph to drag
  them on, since 19 Nov; adding and removing points there, and other curve shapes, are open.)
- 3MF export; solids and booleans; Rhino `.3dm`, SVG/DXF.
- A multi-threaded engine (needs cross-origin isolation); Claude Desktop/MCP control.
