# Dev log

Newest first. Each entry: what landed, numbers, anything left open (which also goes on the
roadmap's "Open" list). Keep it short; it's how the next session (human or agent) picks up.
Headings end with the branch that wrote them (`general-manager` or `recipe-developer`,
[working-together.md](working-together.md)).

Archives: [October 2026](devlog-2026-10.md), [November 1–14](devlog-2026-11.md).

## 2026-12-30: the Folded champagne glass, and fields 10–20× faster (recipe-developer)

- **Folded champagne glass** template ([folded-glass.md](folded-glass.md)): the owner's "rose" from the
  claude.ai connector, made smooth:
  - every turn into a wing and at its tip is a half circle (no 90° corners);
  - the wings open and grow in softly (no point where they start or fade);
  - each layer is spread evenly along its length, so no stair-steps at the slot (the connector's line
    climbed on the spot there);
  - **Air between the wings** spaces only the folds' rings; the glass wall stays closed.
- **Fields work each shared input out once per point** (`field.rs`, a flattened program per deep field).
  Down the tree, a value read in many places (a recipe's radius) was worked out again for every place:
  - the connector's glass took 5.4 s in the app, now 0.4 s; the new template takes 1.3 s;
  - every result is the same bit for bit, and the approved prints are unchanged.
- Tests: the glass's smooth line and ring spacing; the program against the tree.
- Open: a print of the new glass.

## 2026-12-28: the Mac installer checks that Funnel is on (claude/funny-davinci-dmptcj)

- `install.sh` saved the public address and said "Done" even when Tailscale Funnel wasn't allowed
  yet, and the next run then skipped Funnel. It now asks Tailscale whether Funnel is on, saves the
  address only then, and checks a saved `.ts.net` address again on every run.
- The guide ([mac-server.md](mac-server.md)): turn off Tailscale's key expiry, or the connector
  goes offline after 180 days.
- Run on Linux with stand-ins for Tailscale and launchd. Open: a first run on a Mac.

## 2026-12-28: the Coil's fillet at full plastic (coil-fillet-plastic)

- **Fixed:** the Coil's fillet laid as little as a quarter of a bead, nearly three times as fast, where
  it left the bottom (Bruno saw it in the preview): its turns go outwards more than up, and
  `spiralize` gives a turn the plastic of its climb. Each is a whole bead again, at the stem's flow
  from the bottom's middle into the wall. The first test only looked at the share of the bead's own height.
- A small fillet is one turn: `fillet` in, a layer up (it was never less than a layer in, in two turns).
- Recipe only; without a fillet the G-code is exactly as before. Rust tests: the plastic, and the flow.
- Open: a print on the G1.

## 2026-12-28: lines across the long bends (claude/eloquent-carson-kr9ly1)

- **`fill(…, across: bend_lines(s))`** (the owner's wish: the stool's long bends fold well only at the
  corners, where the lines cross them). The lines go up and down over a long bend in narrow fingers, as
  far inside as outside, with `edge: 4` lines whole along the edge and a straight seam. The stool's
  four long bends: crossed 99 %, from 37 %; the line is as long as before. New `across.rs`.
- **`fill` is always one line now:** rings that don't follow on are hooked on instead of travelled to,
  round big holes too. Projects saved before get that by themselves.
- Fold stool and Folded sheet: **Lines across the long bends** (on) and **Lines along the edge beside
  them**. Off, the stool's line is exactly the one that printed.
- Tests: every bend crossed at other sizes, lines, folds and bolts; one line that never runs over itself.
- Open: a test print folded, lines along against lines across.

## 2026-12-28: a fillet from the Coil's bottom into the wall (coil-fillet)

- **Fillet** in the Coil's Start group (Bruno: "a small fillet, not a change in flow"), as the
  Vessel's: the bottom carries on up into the wall in one line at full plastic. Before, the wall
  started from nothing on the bottom's outermost ring, which the pellet extruder can't follow.
- Recipe only, for the lamp and the tests. 0 (the default): the toolpath is exactly as before. Rust test.
- Open: a print on the G1; the settings window's shape and physics still draw the wall straight down.

## 2026-12-28: bolt holes without travels (claude/eloquent-carson-kr9ly1)

- **`fill`'s lines part round a small round hole and carry on** (the owner's wish: bolts instead of
  gluing the joints, but no travels). The Folded sheet with 8 holes goes from 9 travels to 1, the one to
  the start; the Fold stool with bolts makes no more than without. Projects saved before get it by
  themselves. `holes: "rings"` is the old way; big holes and ones that aren't round still get it.
- How (`around.rs`): filled as if the hole weren't there, then the plane round it stretched open,
  each move extruded for the width it has left. The sheet's edge line stays put where it can.
- `subdivide` keeps a curve's own bead.
- Open: a test print of a hole at 6 mm lines, whether the squeezed lines hold their width.

## 2026-12-28: templates saved from the app get published (claude/trusting-planck-fahgrz)

- Fixed: both templates the owner had saved were refused. The publish check ran the tests of our own
  recipes on them: "trumpet vase" because its overhang slow-down was saved at 50 % (ours are off by
  default), "Vessel (mikeller gals)" because the simulation saw a hanging move in its first layers
  (it no longer does on today's engine).
- The check now asks only what any template must do: open, print, make its files, start on the bed.
  The recipe tests run on the frozen copies (all the same as what shipped), so none is lost. Making
  other settings the Vessel's default would have failed the same way; it passes now.
- A refusal says why, in the failed check's words, without the test runner's codes.
- The smoke test reads the gallery's list instead of a fixed one, which any saved template broke.
- Both templates are in the gallery, as they were saved (the Vessel's recipe of 19 and 20 Dec).

## 2026-12-27: bumps inside the Coil that hold its direction (coil-bumps)

- **Bumps** (the owner's idea): on the last bonded turn under the opening (or some turns lower), bumps
  on the inside for the tight cord to lie between, so the folded lamp stays turned the way it's put.
  The line gets wider and swings in, so the outside stays smooth; slower by as much, at a steady flow.
- New general step, `nudge(path, x, y)`: a toolpath's points moved sideways by fields. A spiral
  through curves can only change from turn to turn, so no step could shape one turn alone.
- Off by default: the G-code is as before. Rust and node tests.
- Open: a print on the G1: whether the cord holds, and whether the first open turn sticks at them.

## 2026-12-27: the Fold stool's halfway tie wraps (claude/eloquent-carson-kr9ly1)

- **Tie halfway down** is "wrap" by default (the owner's wish), like the feet: the flat pattern and
  the G-code that printed. "tab" and "none" are still there.

## 2026-12-27: folding sheets, and the Fold stool (claude/eloquent-carson-kr9ly1)

- **Sheet metal inside EasyCAD** ([folding-sheets.md](folding-sheets.md)): `sheet` and `flange`
  design a part folded; `flat`, `bend_lines`, `hinge`, `fill`, `fold` and `joints` print it flat,
  thinner along the bends, and show it folded. Also `nearest`, `subdivide`, `snap`, and `place` with
  `x`, `y`, `tilt`, `turn`.
- **Fold stool** template: the owner's stool from its settings alone. Against their SolidWorks and
  Grasshopper files: flat pattern within 0.1 mm, 44 bends within 0.011 mm, plastic within 0.03 %.
- **Folded sheet** template: a base with a table of folds per side, corner tabs, bolt holes.
- The 3D view, playback and render show the folded print; the Prints view and the G-code are flat.
- Solids' flat ends are cut into triangles that keep to the outline (a fan from the middle left it
  on forked shapes), and their faces point out. `show` of an empty list draws nothing, no warning.
- Open: no print from EasyCAD yet; see the roadmap for what the steps can't do.

## 2026-12-27: a hole in the Fruit bowl's bottom (bowl-hole)

- **Hole in the middle** (mm, with the filleted bottom): the bottom's spiral starts further out, for
  the cord when the bowl hangs as a pendant. Recipe only; at 0 the G-code is as before. Rust test.
- Open: a print on the G1: how much wide beads close the hole.

## 2026-12-26: the Coil's middle cord sits in the middle (coil-middle-cord)

- Fixed: hang middle held the coil by its top end. The app holds a percentage as it's shown (50), and
  the preview read it as a share (0.5). The tests' settings now hold percentages as the app does.

## 2026-12-26: the Coil hung from one cord in its middle (coil-hang-middle)

- **Mount: hang middle** (the owner's sketch): the bonded middle lies on its side under one cord and
  both halves droop into fans, their ends free. **Cord holds it at** moves the cord along the coil;
  off balance the lamp tilts, and the readout says how much.
- **Cord along the inside** (on): keeps the inner edges together, so the turns fan. Off, the released
  turns stretch like a hanging spring; no size tried gives the sketch that way.
- Each half is solved with the Newton's method the rigid ends use: a few milliseconds.
- Preview only: no G-code changed.
- Open: turns sliding past each other isn't in the model; no print of this kind yet to check it.

## 2026-12-26: the Coil's preview opens as drawn (coil-opens-as-drawn)

- The physics releases the sections as they're drawn. It used to release wherever the turn time
  predicted a slip, so a bead too big for the flow opened the whole coil, and a print problem looked
  like a shape problem (the owner's Ø140 arch, twice). The bead's colours still show the prediction.
- The editor's bottom line says what's missing: "bonded turns take 127–144 s: needs flow 271, or a
  smaller bead".
- An arch whose far end lies flat on the table "stands on both ends" (it said "falls over").
- Preview only: no G-code changed.
- Open: the 80 and 130 s limits come from a 4 × 6 bead; a thicker one stays warm longer.

## 2026-12-26: the Coil hung from two rigid ends (coil-rigid-ends)

- **Mount: hang rigid**: both ends held where they are, with **Distance between the ends** and **Both
  ends angled in** (−90…90°). It replaces "Ends held by: rigid fitting"; projects saved before
  still open as they were.
- Fixed: changing the angle turned only the second end in the preview, as the first kept its old
  tilt.
- Held at both ends, the coil is solved in the ends' own plane by Newton's method (two unknowns a
  turn, two starting poses, the lower kept): under 0.3 s and the same both sides, where the steps
  chained from one end took ten seconds and could stop lopsided or short of the far end.
- Preview only: no G-code changed.
- Open: a hanging print to check it against.

## 2026-12-26: the Coil's stiffness 2,500 MPa (coil-stiffness-2500)

- The default is 2,500 MPa (was 2,700): print 36's head hanging free past a table's edge rests at
  about 139° in the owner's photo, which the model now gives. The entry below fitted 130°, an
  estimate from an earlier photo.
- Open: the real head hangs about 15 mm lower than the model's; weigh print 36.

## 2026-12-26: copies in a zigzag (copies-alternate)

- **Copies: stagger every other column only** ([printers.md](printers.md)): columns 2, 4, 6 … move by
  the Y stagger and the rest stay, so twelve 200 mm vases fit the G1's bed where a grid takes nine.
  Off by default; nothing changes for a saved project.
- Open: no run of copies has a gantry or toolhead check yet; the twelve hasn't been printed.

## 2026-12-26: the Coil's physics fitted to the owner's prints (coil-physics-fit)

- A released turn now also has a coil spring's own bending stiffness (it counted too little of it),
  and the default stiffness is 2,700 MPa (was 16,600, five times too stiff). With one number the model gives
  print 36's resting angle (128°, about 130° on the print, from any push) and print 31's stretch.
- Settling a standing coil no longer jumps past the pose it comes to rest in.
- Preview only: no G-code changed. Projects saved before keep their own stiffness.
- Open: weigh print 36; a hanging print to check the pendant; a light's weight in a standing head;
  arches (both ends on the ground).

## 2026-12-21: a new template, the Stacking pendant (claude/lucid-heisenberg-865qo4)

- **Stacking pendant** ([stacking-pendant.md](stacking-pendant.md)): a hanging lamp of shades that
  screw into each other, in three prints: a cap whose disc rests on the lampholder, a connector
  with a step in its wall (printed once for every shade but the lowest) and a closed bottom.
  Rust tests: the necks and the walls they screw into at their radii and exactly a pitch a turn,
  the same G-code however many shades, the hole against the holder. No approved print changed.
- **The app**, for any recipe: a printed part shown again elsewhere (`place`) counts as that part,
  so its colour, its toggle, the Plan, its light and the Render include every copy; the
  simulation counts it once. A port named `holder` says where the lampholder is for a lamp that
  rests on it instead of screwing on.
- Open: a test print (the fit, the stop, the disc under the lamp's weight, the heat); "taken
  apart" isn't offered for parts the recipe places itself.

## 2026-12-22: the Spaghetti bowl with every line loose (all-spaghetti)

- **Inside: spaghetti**: no clean circles, bottom and wall all loops, with a density setting; about
  a quarter less plastic than with clean circles. The clean version's toolpath is unchanged. Test.
- Open: a test print (how much the hanging stretches sag, how strong the open bottom is).

## 2026-12-22: Spaghetti bowl template (spaghetti-bowl)

- New template **Spaghetti bowl** ([spaghetti-bowl.md](spaghetti-bowl.md)): half a globe with a
  clean circle inside and a loose turn outside in every layer, one line. The outside is drawn
  random loops (a pattern number) or falling plastic (the nozzle high above). Steps only, no
  engine change. Rust tests.
- Open: test prints on the G1 (5 mm nozzle): whether the falling plastic holds on to the clean
  wall, whether the loops droop, whether the nozzle brushes the pile.

## 2026-12-22: the purge's string snapped off, and the Fruit bowl's fan (purge-snap)

- **After the purge** settings (Print tab, the Ginger): coast, retract, lift, wait with the fan
  on, snap off to the right, then over to the print high instead of low across the bed, so the
  purge's string no longer ends up under the first layer (`purge_snap.rs`). After the start
  block, which is unchanged; all 0: the G-code is unchanged.
- Fix: the **Fruit bowl's part fan** ran at a hundredth of its setting (100 % printed as 1 %:
  `fan(level:)` takes 0–100, a `%` setting is 0–1). Rust test. Saved projects keep the old recipe.
- Open: tests on the G1 of the snap after the purge.

## 2026-12-22: a print can end by snapping off (end-snap)

- **End** settings (Print tab, every recipe): after the coast and the retract, **then lift
  slowly** (at a lift speed), **wait there**, **snap off, onwards** (level at the travel speed, the
  way the line was going). For a vase whose line stops at its full thickness instead of ramping
  down (Bruno: the ramp drooped out at its end). All 0: the G-code is unchanged. A straight lift
  that lays nothing is left alone by the minimum layer time.
- Open: a test on the G1 (how much to retract, how long to wait, whether the neck breaks clean);
  its `max_extrude_only_distance`, which caps the retract.

## 2026-12-21: the Fruit bowl's fillet carries straight on from the bottom (Brunos-branch)

- `vase_revolve` gets `ramp` (default true): false leaves out the ramp turn, the first turn
  following the profile from its first point at full extrusion. Engine test.
- The fillet starts `fillet` inside where the drawn profile is `fillet` up (it stepped out only
  1.5 mm on the default's foot, which leans in), with the compensation's squeeze and no ramp:
  one spiral from the middle into the wall at the same extrusion, as Bruno's Vessel G-code.
## 2026-12-21: the Fruit bowl's bottom is the Vessel's fillet (Brunos-branch)

- Bottom is now open or a fillet, as the Vessel's: a spiral out to `fillet` inside the foot, the
  wall carrying on from its edge and rounding up into the drawn profile. Replaces the layered
  bottom (spiral, then rings: a crescent, then steps, a hole in the middle and printed steps
  between layers). Rust test: one line, the bottom out to the fillet, the wall meeting the
  drawn profile at the fillet's top.
- Open: the editor draws the drawn profile, not the fillet.
## 2026-12-21: the Fruit bowl's bottom reaches the foot all round (Brunos-branch)

- The bottom's layers are rings linked into one line (staircase), not a spiral: the spiral's
  last loop ran in by up to a line, leaving a crescent under the wall's first turn. Scallops
  never start before the wall's first turn is down. Rust test.
- Open: the Coil's bottom is still a spiral, with the same crescent (its tests count on it).
## 2026-12-21: the Vessel's ironing can run lower (main)

- **Vessel**: "Ironing lower by" (mm, 0 to 20, at most a layer): the ironing turn runs that far
  below the top, to reach a closing bead that sagged (Bruno's 8 mm layers: the nozzle passed
  over it, so the wipe at the end didn't work). 0 is as before. Test in `vessel_tests.rs`.

## 2026-12-21: the Fruit bowl takes taller, wider beads (Brunos-branch)

- Line width up to 20 mm, layer height and first layer up to 12 mm (were 12 and 6), the brim's
  to match: for the 8 mm nozzle. Rust test at 12 × 10 mm with a bottom and scallops.

## 2026-12-21: the scallops reshape the vase's last turns again, at full reach (main)

- **Vessel**, Scalloped rim (Bruno: the vase must carry on at the same bead and height, only the
  last layer's shape changing, the closing turn and ironing on top of the scallops): the
  scallops are the wall's last `scallop_turns` turns again, but at full reach from the layer seam
  where they start (the spiral passes its seam half way between two layers' heights, found from
  the contour's layers), not growing in. The closing turn and the ironing follow them (the
  ironing waves the rim curve). The level layers on top and the separate plain cap layer are
  gone. Off, the G-code is unchanged.

## 2026-12-21: the Fruit bowl's scallops cross, from any height; one line from the bottom (Brunos-branch)

- `wave` gets `bump` and `gap`: every half-wave a bump pushing only out (sin^bump), a share of it
  flat round its ends; with a fractional count they move round every turn. Engine test.
- Fruit bowl: Scallops (replacing the rim's turn count) from a height up, `scallop_shift` per
  turn (50 %: crossing). The bottom's layers alternate out and in, the wall's seam at +X and
  every part linked: no travel from the middle of the bottom into the wall.
- Open: whether crossing scallops in the air hold on the G1; the printed step between bottom
  layers (a vertical move in the middle or at the foot) may leave a small blob.

## 2026-12-21: the scallops as level layers on top, and a closing layer (main)

- **Vessel**, Scalloped rim: the scallops are now level layers on top of the rim (the wall's top
  contour, waved), each at full reach from its first scallop, instead of the wall's last turns
  growing into them. "One plain layer on top of the scallops" adds a level layer over them whose
  extrusion ramps down to nothing round the turn. Each layer is one line; the nozzle steps up at
  the seam between the wall and the scallops. The vessel grows by those layers. Off, the G-code
  is unchanged.

## 2026-12-21: the Fruit bowl's scalloped rim (Brunos-branch)

- The Vessel's scalloped rim on the Fruit bowl (group Scalloped rim, off by default): the last
  turns pushed out in U-shaped scallops over the rim. Rust test; frozen copy updated.

## 2026-12-21: the Fruit bowl can have a bottom (Brunos-branch)

- New setting **Bottom** (layers of flat spiral; 0: open, the default) under Start: the Coil's
  bottom, spiralling from the middle out to the foot's first circle, the wall climbing onto it.
  Rust test (`fruit_bowl_tests.rs`); the frozen template copy updated.

## 2026-12-21: the scalloped rim runs along the wall between scallops (main)

- **Vessel**, Scalloped rim: "Along the wall between scallops" (mm, default 10): between each
  two scallops the line runs that far along the wall, on the turn below, holding each scallop
  and keeping it apart from the next. The amplitude is now the wanted push divided by the sine:
  0 for the gap, then |sin| to the shape's power over the rest of each share.

## 2026-12-21: the Vessel's scalloped rim (main)

- **Vessel**: "Scalloped rim" group: the last 0 to 10 turns pushed out in U-shaped scallops side
  by side (count, reach, shape), printed level so they reach out over the edge in the air and
  droop as they cool (after a reference vase with a looped frill). Made with `wave`: an amplitude
  field that takes the sine's sign by the angle from the seam turns its in-and-out into |sin|, one
  scallop per half-wave, so the count is even; the reach grows over the first scalloped turn.
  Ironing is skipped with scallops. Off by default (same G-code). Test in `vessel_tests.rs`.
- Open: the sign follows the angle round the axis, the wave the path's own turn: exact on round
  cross-sections, approximate on long or pointed ones. A test print with the 8 mm nozzle.

## 2026-12-21: the end of each print: coast, wipe, a rising exit (claude/stoic-rubin-a9kl9m)

- **End** settings in the Print tab for every printer but the robot (all 0: off, no G-code
  change): coast (the last mm laid without extruding), an optional retract (mm³, pushed out again
  before the next extruding move), a wipe back along the bead at its height, and an exit on back
  along it, rising and drifting inward. For the pellet extruder's ooze: the ramp down dragged the
  extra plastic along the rim and the straight lift pulled a point. Each copy ends this way.
- `crates/core/src/finish.rs`, applied in `files::printed` and `Evaluation::for_printer` before
  the copies; `EventKind::Retract` in the G-code; the header line `; the end: …`.
- Not yet: printed and tuned on the G1. Touches `gcode.rs` (the retract): for the owner's review.

## 2026-12-21: copies centred, and a prime line leads straight into its copy (claude/stoic-rubin-a9kl9m)

- The copies' grid is centred on the recipe's origin (the middle of the copies sits where the
  single print would), not started from it.
- From a prime line the nozzle hops only one layer up and over to its copy's start, instead of up
  over the tallest copy and back down, which let the primed bead stop flowing. The travel to the
  prime line still goes up over the copies. `copies::arrange` joins each line to its copy first.

## 2026-12-20: copies on the bed, with prime lines (claude/stoic-rubin-a9kl9m)

- A production run from the Print tab: **Copies** in columns and rows, centre-to-centre spacing
  (negative: the first copy at the other end), the whole grid centred on the recipe's origin, a Y stagger per column (so the X gantry never passes over a
  finished copy), row by row or column by column, travels a set height above the tallest copy
  (straight up, across, straight down). One G-code; each copy prints as the single print, its part
  fan off for its first layer. Optional **prime line** before each copy (length, start offset from
  the copy, flow; the first copy only if asked), a print aid.
- `crates/core/src/copies.rs` (`arrange`, on `join`), applied in `files::printed` after scaling and
  before the minimum layer time; `Evaluation::for_printer` shows it in the 3D view, the bed check
  and the estimate (the wasm `evaluate`'s printer argument). Off by default: no G-code changes.
- On the owner's vase, 2 × 2, 300 mm apart, 100 mm stagger, 50 mm prime lines: travels at 272 mm
  (252 + 20), four times the extrusion, 60 ms to make. Tests: `copies::tests` (layout and order,
  copies identical, high travels, fan per copy, prime lines). No gantry or toolhead checks yet.

## 2026-12-19: a minimum layer time (claude/stoic-rubin-a9kl9m)

- The owner's vase prints worse at its throat: 33 s a turn there against 52–106 s elsewhere, at
  the same 125 mm³/s. Every printer now has **Min layer time**, **Ease in below** and **Slowest for
  the layer time** in the Print tab (off by default: no G-code changes, approved prints as they
  were). Short layers slow down, eased in, never under the slowest share; at a set flow the flow
  drops with the speed.
- `crates/core/src/cooling.rs`: per printing move, how long ago the plastic under it was laid (a
  grid over the bed; each cell keeps when its layer first covered it and the layer below), the
  wanted time a smooth curve of it, the factors eased over five line widths. Applied after
  scaling in `files::printed`, and in the app's evaluation (`Evaluation::cool`, the wasm
  `evaluate`'s new `cooling` argument) so the estimate and speed colours show it. Also a recipe
  step, `min_layer_time(path, seconds, ease, slowest)`. About 8 ms on the vase.
- On the vase, 45 s eased below 60 s: turns from 103 mm up take 45–47 s, 51 → 57 minutes.
- Tests: `cooling::tests` (spiral and ring cylinders slow to 45 s, the floor, eased, off, the
  step and the printer setting agree, the evaluation's time) and
  `a_minimum_layer_time_slows_the_gcode_and_says_so`. Not printed yet.

## 2026-12-19: slower on squeezed overhangs (claude/stoic-rubin-a9kl9m)

- Every template with overhang compensation by layer height (Lamp, Lampshade, Fruit bowl, Vessel,
  Salt shaker, Pedestal table, Nutcracker, Petal) has a new **Slow down with it** slider
  (Overhangs, 0–100 %, off by default, so no G-code changes): the speed follows the layer's
  squeeze, × that slider. A turn squeezed to 5 % of the layer runs at 5 % of the speed at 100 %,
  at 52.5 % at 50 %. At a set flow the flow drops with it; the bead stays the same.
- The lamps and the fruit bowl know their squeeze turn by turn, so they multiply their flow by
  `1 - slow_down * (1 - squeeze)`. The others pace with `contour` or `thread_shade`, so a new
  general step, `slow_overhangs(path, by)`, measures each move's real rise with the deposit
  simulation (`Beads.gaps`, the unclamped gap under the nozzle) against its planned layer. A 45°
  cone paced by cos 45° slows to 0.67–0.68 (0.71 asked); a straight wall reads 0.99 and keeps its
  speed (under 3 % is ignored). It adds 30–90 ms to an evaluation when it's on.
- Tests: `slow_overhangs_follows_the_squeeze` (straight, cone, 50 %, refusals) and
  `every_overhang_slider_slows_its_overhangs` (every slider at 100 %: no move faster, some slower).
  The Petal's default wall hardly leans, so it has little to slow.


## 2026-12-16: the P1P's file for Bambu Connect, as Bambu Studio writes one (claude/stoic-rubin-a9kl9m)

- Bambu Connect refused EasyCAD's `.gcode.3mf` ("not supported"), and Bambu Studio warned the
  filament mapping didn't match. The file now follows Studio's sliced-file writer
  (`bbs_3mf.cpp`, 02.09.02.62): `project_settings.config`, the filament map in every file, a
  thumbnail of the toolpath (a small PNG writer, no new dependency), `filament_sequence.json`,
  `plate_1.json` and Studio's version stamps. The filament is always Generic PLA, white: set
  the printer's external spool to Generic PLA and it matches ([printers.md](printers.md#sending-a-print-to-the-p1p)).
- A plain `.gcode` in Studio takes its material from the project's filament list, not the
  G-code (`SelectMachine.cpp`), so nothing in the G-code changes; printers.md says what to set.
- Tests: the filament and its map agree in every file; the thumbnail is a valid PNG of the
  print.
- The owner's first try: Studio opened it and mapped PLA to the external spool, but the P1P has
  a 0.8 mm nozzle and the file said 0.4; Connect crashed ("reading 'map'"). So: a **Nozzle
  size** on the P1P (Print tab, 0.2–0.8 mm, into the file; anything else refused), the plate's
  outline and object (`plate_1.json`'s `bbox_objects`, the slice info's object and layer
  filament list, as Studio writes them), and a 3 px thumbnail line (1 px broke up small).
  Open: not yet sent from Connect to the printer.


## 2026-12-15: more room for the settings on a phone (claude/stoic-rubin-a9kl9m)

- The grey band at the bottom on an iPhone (the home-screen app) is gone: the page is pinned
  to the screen's edges instead of `100dvh` (which came out about a status bar short there),
  and the panels scroll down to the bottom edge, clear of the home indicator.
- A grip under the 3D view sizes it: drag it (kept on the device), or double-tap for a small
  view and back. A small view keeps one row of buttons (no play, legend or colour rows).
- Tested in Chromium with iPhone emulation (smoke test: the panels reach the bottom, the grip
  shrinks the view and a double tap brings it back). Open: not yet seen on the owner's iPhone.


## 2026-12-21: The vessel's ironing turn (recipe-developer)

- Top → "Ironing turn" (off by default) and "Ironing speed": after the closing turn or the open
  spiral's end, one more turn round the rim at the top's height, nothing extruded, straight on
  from the seam. From existing steps (`toolpath` of the top layer, `adjust(extrude: 0)`,
  `join`). Rust test: the print unchanged up to there, then one full flat turn, no plastic, no
  travel, with the closing turn on and off.

## 2026-12-20: A flared rim's last turn paced like the rest (recipe-developer)

- `contour` with `pace` read the wall's lean a little above and below each step; past the top
  the seam stops moving, so near the rim the lean read as upright and the last step got a whole
  layer. On a rim flaring far out (the owner's tall vase: a waist arc to 90 mm, ~80° at the
  rim) the last turn then jumped 13 mm out and 4 mm up in one go, faster, at some top radii and
  not others (whether the second-last layer landed close under the rim). The lean is now read
  inside the surface at both ends (`surface.rs`, `stepped_contour`). The approved prints'
  G-code is unchanged. Rust test: cones from 60° to 80°, every layer paced alike.
- Checked over the owner's second flared vase (`fixtures/recipes/flared-rim-vase.easycad`) at
  every height, top radius, waist, layer, pace, steep curve, pivot, size, line and fillet the
  recipe accepts: every turn steps out evenly to the rim (pace 0 spreads its turns as the rim
  flares, as unpaced layers do). A Rust test sweeps its height, top radius and pace.

## 2026-12-20: The vessel's profile drawn as a curve (recipe-developer)

- The Vessel's Profile has a fourth choice, "curve": its `curve` setting (rows of height 0..1,
  radius, how the curve passes) drawn with handles in the settings window, the Fruit bowl's
  editor (`web/js/vessel.js`): drag, double-click to add or remove, corners and tangents, red
  where the wall leans past 55°. The recipe reads it with `table_graph`, the bottom and fillet
  follow its first row. The default stays "spline". Rust test (the wall's radius follows the
  rows, three bottoms) and a smoke-test check that the editor shows.

## 2026-12-15: The part fan on where the wall starts (recipe-developer)

- A new printer setting, "Part fan on where the wall starts" (`fanAtWall`, Rust
  `Profile::fan_at_wall`), on by default: the automatic fan comes on just before a vase wall's
  first climbing move, so a wall straight off the bed (the vessel's open bottom, a thread after
  its brim) gets it from its first move instead of after its first turn. Flat bottoms got it
  there already; ring-fill bottoms in layers keep it after their first layer. Off: EasyGCode's
  way, which the golden tests keep. The approved prints' G-code is unchanged. Rust test over
  the vessel's five bottoms.

## 2026-12-15: The log spiral follows the bulb; printer settings in the settings file (recipe-developer)

- The Lamp keeps which way its bulb points in the recipe (`param bulb_away`), so the light's
  centre, and with it a log spiral shade's focus, follows the bulb when the shade is turned round
  it. ↓ on the socket's shade, ⇅ and Render's "Shades hang" set it; projects without it keep the
  view's hang. Rust test: the focus moves, a spiral that can't reach it says so.
- "Save settings" now also writes the printer settings (Print tab, export scale) and "Load
  settings" puts them back (`settingsFile`/`settingsFilePrinter`, version 3). Older files load
  as before.

## 2026-12-14: Turning a lamp's shade round without its bulb (recipe-developer)

- The owner's ask: ↓ on the shade turned the shade and the bulb together. On the shade on the
  socket it now keeps the bulb as it was (the view's `hang` turns with it), so only the shade
  turns, in the Plan, the 3D view and the render. The Plan also has a ⇅ button for the bulb
  alone (the Lampshade has no ↓). `docs/lamp-builder.md`.
- Still open: a log spiral's focus (the light's centre in the recipe) still assumes the bulb
  inside the shade.

## 2026-12-14: Template history and variants (recipe-developer)

- **History:** Edit, then a template, lists every version of its file (GitHub's history, read
  without a password). Open starts a project from an old version; Restore makes it the default
  again as a new version, so nothing is lost.
- **Variants:** "Save as variant of X" publishes a copy that remembers X (`parent` in
  `index.json`); the gallery shows it after X. "Merge into X" makes its settings X's defaults
  (values only, or with the recipe) and can take the variant out after.
- Commands for all of it on `window.easycad`; `docs/templates.md`.
- Still open: trying a variant on a preview site before it goes live.

## 2026-12-14: A Templates page, and templates changed from the app (recipe-developer)

- **Templates page** instead of the drop-down: a grid of every template, each a picture of its
  default toolpath (drawn in the app by an engine of its own, kept until the template changes),
  its name underneath (`web/js/gallery.js`).
- **Changing templates from the app:** make the project the new default of its template (only
  the values, or with its recipe changes), save it as a new template, or take one out of the
  gallery. Filed as an issue through the proxy (`POST /template-change`), published by the new
  Template change workflow (checks, commits to `main`, CI deploys; undone if CI fails). The app
  shows each change until it's live. `docs/templates.md`.
- The template list is `web/templates/index.json` now (the app, the service worker and the
  claude.ai connector read it), not code.
- Tests that need a template's recipe read frozen copies in `fixtures/templates/`, so new
  defaults from the app can't break them.
- Still open: the in-app agent has no tool for these yet (the commands are on `window.easycad`).

## 2026-12-13: the Coil lamp's bottom at the stem's flow (Brunos-branch)

- The lamp's bottom (or flat ring) runs at the flow its first bonded turn takes (stem turn in
  `turn_bonded` seconds, never past `flow`), not at `flow`, the wall's most: at flow 200 the bottom
  of print 37 made the G1's big motor skip. The tests keep their flow.

## 2026-12-13: spiral bottoms keep their pitch into the middle (recipe-developer)

The owner's vessel (fillet 16.3 mm) printed a bottom with a loose curl and a gap in the middle,
and nudging the fillet made it come and go. `link_rings(…, "spiral")` from the centre out steps
rings in a line at a time from the outline, so 0.5 to 1.5 lines are left in the middle, and it
always opened with one whole turn onto the innermost ring: up to 1.5 lines of pitch there. The
opening now runs only as much of a turn as the middle needs (its size over the ring step),
starting that far back round from the seam, so the pitch is the same all the way in, whatever
the size; the seam stays where it was. Every bottom spiral from the middle gets it: the vessel's
fillet bottom, the coil's bottom, the nutcracker's discs, the salt shaker's. Test:
`a_spiral_from_the_middle_keeps_its_pitch_whatever_the_size`.

## 2026-12-13: G-code at a scale, for test prints (claude/stoic-rubin-a9kl9m)

- The Settings tab's Export has a **Scale** field (`1:10`, `10`, `0.1`, `2:1`): every print
  file is the toolpath at that size (positions, line widths, layer heights) on the chosen
  printer's bed, its flow at most that printer's max flow (the P1P's 20 mm³/s) and what the
  smaller bead carries. Saved in the project's `#~ printer` line; the buttons, file names
  (`-1to10`), G-code header and Print tab estimates follow it. Agents: `set_printer`'s `scale`,
  in the app and both connectors. Engine: `Toolpath::scaled`, only when not 1:1, so unscaled
  G-code is unchanged ([printers.md](printers.md#test-prints-at-a-smaller-scale)).
- Tests: Rust (a 1:10 cylinder on the P1P: positions, widths, feed, volume; bad scales; a flow
  too fast for a small bead), node (the scale's parsing and estimates, the connector), the
  smoke test (the spiral disc at 1:10 and back).
- The Print tab no longer checks the line width against the P1P's nozzle (it warned outside
  1–2×): the owner has printed 5 mm lines from a 0.8 mm nozzle. Flow and bed remain.
- Open: a first test print of a G1 project at 1:10 on the P1P.
- [mac-server.md](mac-server.md) starts with where the Mac connector was left: what's done, and
  the setup step by step, for when the MacBook is ready.


## 2026-12-13: the Coil lamp releases by seconds per turn (Brunos-branch)

- The lamp's released sections are now a list (`released`, `[from, to]` mm, any number) and
  release by time, as the G1 tests did (prints 23 and 31): `turn_bonded` and `turn_released`
  seconds a turn, the speed following the shape's width so wide parts don't slow down by
  themselves; the flow setting is the most it may go (a bonded turn too wide for it takes longer
  and warns). The lamp's lift and less plastic are gone (the switch and tall tests keep them).
- The shape editor colours the bead by each height's turn time against `bond_to` / `slip_from`
  (bonds, unsure, slips), drags any section, and shows the turn times and flows; the physics
  releases where it predicts a slip. The Coil Sketcher saves its band as one section.
- Open: fit the times per bead (print 31's base opened at 68 s while the middle held at 68 s);
  the low flow released turns need (about 20 mm³/s at Ø50) on the G1.

## 2026-12-13: the Vessel's waist profile (main)

- **Vessel**: a third profile, **waist**: from the bottom (the size) in or out to "Waist
  radius" at "Waist height", upright there, then to "Top radius" at the rim. Curve **arcs**: each
  stretch one circle, R = (d² + L²) / 2d, so the two meet without a kink (a turned or spun
  profile); a stretch that would turn past level is refused. Curve **smooth**: each stretch a
  parabola, upright at the waist (on gentle curves almost the same as the arcs). The spline and
  arc profiles are unchanged (same G-code). Tests in `vessel_tests.rs`.

## 2026-12-13: the Vessel's big beads and layer test (main)

- **Vessel**: slider limits raised for the 8 mm nozzle's experiments: layer height up to 10 mm,
  line width up to 12 mm, flow up to 500 mm³/s (the 8 mm nozzle's ceiling).
- **Layer test** group: the wall in equal bands, each its own layer height, evenly from the
  first band's to the last's (default 6 → 8 mm in 3 bands); `contour`'s layer and the bead's are
  a staircase field of height (`graph` with doubled band edges). Off, the G-code is unchanged.
- Open: test print with the 8 mm nozzle, 10 mm line: where the layers stop bonding and where it
  starts to leak.

## 2026-12-13: the Vessel's arc profile (main)

- **Vessel**: a second profile, **arc** (Profile → "arc"): straight up from the size for
  "Straight up before the arc" mm, then one circular arc to "Top radius" at the rim, leaving at
  "Arc's start angle" (0°: upright, tangent to the straight part; more: leaning out). The arc
  through the rim's point with that start direction is the only one (curvature 2 (d · n) / |d|²).
  An arc that would lean past level before the rim is refused with a message. The spline profile
  is unchanged (same G-code). Tests in `vessel_tests.rs`.
- Open: the rim's lean is not shown; a steep flare on the Ginger needs the pace setting's closer
  layers.
## 2026-12-12: the connector on the owner's Mac, with renders and feature requests (claude/stoic-rubin-a9kl9m)

- `cloud-connector/node.mjs`: the claude.ai connector on a computer of your own (the 2019
  MacBook Pro), projects as files, the same addresses as the Worker (`routes.js`, now shared).
- Renders from claude.ai on it (`renderer.mjs`): a queue, headless Chrome on its graphics card
  (the desktop connector's `Browser`, now exported, with its own profile), pictures kept for
  download. Run here with Chromium in software: a preview through MCP calls, downloaded.
- `request_feature` (after the user agrees; through the AI proxy, else a prefilled GitHub page)
  and `feature_requests`, on both.
- `mac/install.sh` (launchd, power settings, Tailscale Funnel) and `mac/update.sh` (nightly: the
  site's commit and engine). `update.sh` ran against the live site; the Mac setup itself is
  untried on a Mac ([mac-server.md](mac-server.md)).
- The desktop connector's browser no longer takes its process down when it dies, and starts as
  root (`--no-sandbox`, servers only).

## 2026-12-12: the claude.ai connector makes G-code (claude/stoic-rubin-a9kl9m)

- `export_gcode` (EasyCAD's own writer and checks, a 30-day download link, the first lines),
  `set_printer` (printer, machine settings, material, kept in the file), `language_reference`
  (the language guide, the G1's guide and the step catalog), and `new_project` from a recipe:
  something no template makes, e.g. a cylinder of 10 turns at layer 2 and line 5, is a recipe,
  then its G-code. 20 tools ([agents.md](agents.md)).
- The Worker keeps exported files in 1 MB pieces (`/d/<id>/<file>`); checked in `wrangler dev`
  with the vessel's 1 MB G-code.

## 2026-12-10: the claude.ai connector, for sketching from anywhere (claude/stoic-rubin-a9kl9m)

- **`cloud-connector/`**: a Cloudflare Worker running the engine, an MCP server claude.ai adds
  as a custom connector (`/mcp/<EASYCAD_PASSWORD>`), for prototyping from the phone with the
  computer off ([agents.md](agents.md)). 17 tools: projects (new, import, copy, delete),
  settings, colours, recipe edits, `look` and `compare` pictures, `summary`, `open_in_app`.
- **Pictures without a GPU** (`picture.js`): a z-buffer rasteriser with a cut view and labelled
  sheets, one scale for all; ~0.3 s for four views of the Mosso lamp.
- **The app opens links:** `#open=<file, deflate-raw>` or `#load=<https …/f/<id>>`, with
  `&name=`; as Open does, then the address is cleared (`openLinked`, `projectLink` in
  `templates.js`).
- `TEMPLATES` moved to `templates.js` (the connector needs the list).
- CI deploys it from `main` (web job, after the engine is built); it needs **Workers Paid**.
  Untried on Cloudflare itself (checked in `wrangler dev`).
- Open: renders queued for the desktop connector; the two connectors' projects aren't shared.

## 2026-12-10: EasyCAD from Claude outside the app: `window.easycad` and the connector (claude/stoic-rubin-a9kl9m)

- **`window.easycad`** (`web/js/api.js`): the app's commands for agents, one call each: open and
  save project files (as text), recipe and settings (the Chat tab's checks, now shared:
  `checkValues`), printer, exports (base64), the parts' looks and bulb, render settings, taken
  apart, `render` (prepared, framed, rendered and denoised: resolves when done), and `sheet`
  (variants side by side in one labelled picture). Open and Save in the app use the same two
  functions (`openProjectFile`, `projectFileText`).
- **Renders don't stall out of sight:** the render's frames (and Prepare's) no longer wait for the
  screen's when the page is hidden (`later` in `render.js`); a frame waiting when it hides goes
  at once. A render in a hidden pane or a background tab went 0–5 samples in two hours.
- The render API takes the picture's shape (`setAspect`, whatever the window's) and a camera in
  degrees (`frame`: azimuth, elevation, zoom), kept as where the camera was left.
- **The EasyCAD connector** (`web/connector/`): an MCP server with no dependencies that opens
  the live app in a headless Chrome or Edge on the computer (never slowed down) and offers its
  commands to Claude Desktop and Claude Code as 20 tools, reading and writing files on disk;
  `render` writes the PNG, the denoised PNG and the `.easycad` it was made from. Installed once
  as a desktop extension (`easycad.mcpb`) whose launcher fetches the newest connector from the
  site at each start, so it updates with every deploy. `SKILL.md` is its guide for the agent.
  Install: [agents.md](agents.md).
- Tests: `scripts/connector.test.mjs` (in CI). The whole loop was run by hand against a local
  copy (open → set → looks → G-code → render in the background → sheet → save), with software
  graphics.
- Open: a connector on claude.ai for the phone with the computer off; not tried yet on the
  owner's laptop (Windows, its graphics card).

## 2026-12-09: the Spiral wall lamp in one line (main)

- Each flat layer of the [Spiral wall lamp](spiral-wall-lamp.md) is now one continuous line:
  shade spiral out, strip's upper line, once round the socket's hole and half round a line out,
  round the screw, lower line back, half round the socket underneath, to the shade's edge; the
  next layer the same line backwards with the spiral mirrored. The strip is two lines; the
  separate rings, the ring counts and the strip width setting are gone. Only the thread starts
  on its own. Default ~252 cm³, ~35 min.

## 2026-12-09: the Spiral wall lamp (main)

- **Spiral wall lamp** template ([spiral-wall-lamp.md](spiral-wall-lamp.md)): from Bruno's sketch,
  a wall lamp printed flat on the Ginger G1 and heat-bent: screw ring, bend zone, socket ring
  with an E27/E14 thread growing up from it (the Lampshade's helix), bend zone, and a gap-free
  spiral shade whose layers turn opposite ways, closed by a turn of varying width into a true
  circle. Existing steps only (`spiral` by turns, `skip`,
  `helix`, `bead` for the shade's closing turn, `item` to alternate layers). Default ~278 cm³,
  ~39 min, 8 layers.
- Open: a test print (thread fit, the shade in clear PETG, the bends).

## 2026-12-11: the Coil's ladder can slow down each band (Brunos-branch)

The lifted ladder came apart by hand from about 3.8 mm a layer, but its beads went thin and leaned
inwards there, so height and contact were mixed. The owner's idea: keep the layer and the bead,
and weaken the bond with time instead. **Speed (first band)** and **… slower each band** set each
band's speed (the flow with it); test in `coil_tests.rs`. Open: the print (layer 3.5, Ø100,
multiplier 1).

## 2026-12-11: the Coil's wall starts with some plastic (Brunos-branch)

The first PLA tests let go where the wall climbs off the bottom: its opening turn starts from
nothing, plastic and height together. **Wall start: plastic at least** (`start_min`, 0 by default,
so nothing changes until set) keeps the climb's plastic from going below that share. Test in
`coil_tests.rs`. Also learnt on the G1 (5 mm nozzle, recycled PLA): flow 100 made the screw skip,
80 runs (at the edge), with 195 / 195 / 200 °C, auger 6000, fan 100 %.

## 2026-12-11: the Coil's tests get a bottom, a width of their own and bands in layers (Brunos-branch)

For the owner's first PLA coil test on the G1 (5 mm nozzle): does raising the nozzle alone, with
the same plastic, loosen the layers? Three settings in the Coil template, for that ladder:
- **Bottom** (`bottom`, any piece): layers of flat spiral under the wall, from the middle out to
  the wall's circle, the wall climbing onto it; it replaces the flat first ring. A test is then a
  usable cup, with a bigger foot on the bed.
- **Test cylinder Ø** (`test_d`): the tests' own width (0: the lamp's stem, as before).
- **Each band's layers** (`band_layers`): ladder and grid bands counted in layers, exact at any
  layer height (0: by height in mm, as before).
The test: 60 mm, a one-layer bottom, a 10 mm base, 8 bands of 3 layers at 3 × 5 mm, the nozzle
0 mm higher in band 1 and 0.5 mm more each band (3.0 … 6.5 mm over the layer below), the same
plastic; 100 mm³/s, recycled PLA at 180/190/190 °C (the upper zone 10 °C cooler, for the low
flow). About 118 cm³, 20 minutes. Tests in `coil_tests.rs`. Open: the print.

## 2026-12-09: the Fruit bowl, and the Coil's drawing tool shared (Brunos-branch)

- **Fruit bowl** template ([fruit-bowl.md](fruit-bowl.md)): a footed bowl in one vase-mode line
  for the Ginger G1, up the foot, in to the waist, out over a nearly flat dish; open through the
  middle. From existing steps: `table_graph` for the drawn profile, `vase_revolve` with the
  Lampshade's overhang compensation (layer height or width; surface slicing, experimental), the
  Coil's start and brim, slower flow and more fan where it runs flat (`fan` by lean). Default:
  500 × 120 mm, 96 layers, ~1,000 cm³ (~1.2 kg), ~2 h 20 min; its dish leans ~76° and warns past 70°.
- **The Coil's drawing tool shared:** `web/js/profile-editor.js` (moved out of `coil.js`,
  configured by the project: one profile or two sides, an optional band, the warning angle from a
  setting). The Coil uses it as before; the Fruit bowl draws one profile, true to shape.
- Tests: `scripts/fruit-bowl.test.mjs`; the smoke test opens the Fruit bowl.
- Open: a test print (how flat with compensation, fan and flow; surface slicing).
## 2026-12-07: the selected shade's add buttons no longer pile up (claude/stoic-rubin-a9kl9m)

- On a phone, a shade with three free ports (main on the socket: start, end, socket) had three
  up/down pairs that didn't fit above the shade's bar, so they were pushed on top of each other.
  When pairs still overlap after being spread, they now fold into the small round `+`s that
  open into their pair (as with no shade selected). Where they fit, nothing changes.

## 2026-12-06: the plan's light reaches the edges of the view (claude/stoic-rubin-a9kl9m)

- The light was worked out only in a box round the lamp, so with few or no shades it stopped
  in a rectangle round the bulb. The box now covers the whole view and a quarter more (where
  it fades out, out of sight), rounded out to steps of the view's size, so a small pan doesn't
  start it again.

## 2026-12-06: no dark line down the middle of the plan's light (claude/stoic-rubin-a9kl9m)

- The light's picture showed a dark line on the axis: each point's light was divided by its
  own ring's size, clamped to a cell's width near the axis, which left the column on the axis
  with about half the light of its neighbours. Now each column's ring is its exact size
  (π·(rb² − ra²)), and the axis is lit as the columns beside it (a test).

## 2026-12-06: the socket turned round, and the cordless kit without a cable (claude/stoic-rubin-a9kl9m)

- **Socket turned round** (`socket_turned` in the Lamp's Socket group): the holder end for end
  where it sits, its cable end into the lamp and the bulb out of the start's end, for a lamp
  that stands on a base with its battery. The fittings turn in the plan, 3D and render (no
  cable there), the log spirals' light moves with the face (a Rust test).
- The cordless kit's base is at the plan's **bottom** or **top** (was bulb end / cable end,
  which swapped with a turned socket), and the plan hides the cable while the kit shows.
- Open: the bulb of a turned socket at the top of a tube stands out of it; `along` moves the
  holder down into the tube.

## 2026-12-06: the P1P's G-code for Bambu Connect (.gcode.3mf) (claude/stoic-rubin-a9kl9m)

- On the P1P the Print tab has **Bambu Connect (.gcode.3mf)** beside each G-code button: the
  same G-code packaged as Bambu Studio's sliced plate (with its MD5 and the plate's time, weight
  and filament), for Bambu Connect, since Bambu Studio no longer sends a plain `.gcode`
  ([printers.md](printers.md)). In the engine (`bambu.rs`, `Which::Bambu`), so the CLI and MCP
  get it too; the stored ZIP writer moved from the robot's program to `zip.rs`, shared.
- Open: not yet tried with Bambu Connect on the printer; no thumbnail; the P1P only (a P1S or
  an A1 has another model id).

## 2026-12-06: add buttons on a phone, and the cordless kit in the plan (claude/stoic-rubin-a9kl9m)

- **Add buttons:** with several shades and none selected, the plan showed only dots at the
  free ports (the buttons were the selected shade's), so adding a shade seemed impossible. Now
  every free port gets a small round `+` that opens into its up/down pair. A tap that opened one
  no longer counts as a tap on nothing (which redrew the plan and closed it again).
- **Cordless kit** ([lamp-builder.md](lamp-builder.md)): the battery button in the plan draws
  Creative Cables' battery kit (board Ø70 with USB-C, 18650 cell, button, 300 mm wires) in the
  lamp's base, at the bulb end or the cable end, and its bar checks the room round it, the
  button's reach (bases 86–96 mm) and the wires (length, and past the socket). Remembered
  on the device, like the fittings' button.
- Open: the base itself is still a shade of your own (a closed tube on the straight end); the
  kit's board layout (where the cell and the button's two places are) is from the shop's text,
  not measured; the threaded holder's pitch isn't published.

## 2026-12-05: the plan's light traced in 3D, and kept in the PNG (claude/stoic-rubin-a9kl9m)

- The plan's light (`web/js/light2d.js`) follows each particle in 3D through the walls turned
  round the axis (exact ray–cone crossings), and the picture is the light through each cell's
  ring round the axis: it falls off with the distance squared, as light does; the made-up
  fall-off and the ring weighting of the shares are gone. The glass sends light by area.
- The view's PNG keeps the light: its dark ground and picture are painted onto the canvas under
  the drawing (Safari left the picture inside the SVG out).
- Open: a wall is still its centre line, every plastic gives back 85 %.

## 2026-12-05: log spiral shades (PH), and walls past 90° on the robot (claude/stoic-rubin-a9kl9m)

- **Log spiral** shade shape in the lamp ([lamp-builder.md](lamp-builder.md)): a logarithmic
  spiral round the bulb's centre, every ray meeting the wall at the **Spiral angle**; from the
  fillet out to the opening. The light (the socket face plus **Light's centre**, 0: the
  socket's own bulb) rides along every port as its eighth number. Shades in between two log
  spirals are log spirals on the same light, so they nest, PH-style.
- **Past 90°:** along the surface a wall may lean past 90° and come back down (`vase_revolve`
  with `surface: true` takes such a profile); the shade warns it's for the robot. By height it's
  an error saying so (a bell or dome wider than it is tall too, instead of only "make it
  smaller"). The lamp has the Petal's **Robot arm** switch (`tilt`).
- Opening diameters up to 1000 mm.
- Open: not printed. The robot hasn't printed a wall past 90° yet (the nozzle tilts at most 60°,
  so past 90° it lays the bead at 30°+ off the wall). The app's bulb choice (Plan, Render) and the
  recipe's Light's centre are set separately.

## 2026-12-05: the Ampersand logo, one continuous line woven where it crosses (claude/stoic-rubin-a9kl9m)

- **Ampersand logo** template (`logo.easycad`, [logo.md](logo.md)): the owner's ampersand, one
  stroke, printed on the G1 as **one continuous line**: back and forth a layer a pass, climbing
  before each end and turning back on itself, no travel. Each crossing is shared: the first
  passage to arrive dips and lays half the layer, the second runs across on top; the roles swap
  every pass, so the strands interlace, and the last pass puts the later stroke on top.
- **`weave`** (`crates/core/src/weave.rs`): any flat stroke; every move extrudes what's empty under
  the nozzle (a height map of the passes so far), so nothing is laid twice and whatever a pass
  leaves short the next one fills. **`toolpath(…, layered: true)`**: passes that start where the
  last ended carry straight on, each counted as a layer.
- The template tests' hang check leaves out the two bead widths after a turn back on itself: the
  simulation takes the fresh bead under the nozzle for its own and reads the turn as hanging.
- Seen in the fuzz test: the Champagne glass with a 1 mm arc step (a damaged recipe) takes over
  20 s in a debug build; a template named to sort first lands a case on it. Not changed here.
- Open: not printed yet. The turns lay a little extra on the ends (a line's length at 70 % of a
  layer where there's nothing to fill); a stroke bolder than one bead.


## 2026-12-05: shades in between, fine-tuned one by one (claude/stoic-rubin-a9kl9m)

- The shades in between are the base, each one then tunable: **Blend** (now shown), **Opening
  wider by**, **Taller by** and **Bulge**, on top of its blended curve. `set_between` keeps a
  shade's own blend-only settings when the number in between changes.


## 2026-12-05: shades in between (claude/stoic-rubin-a9kl9m)

- **Lamp: "Shades in between"** on a shade mounted on another (its settings and its Plan bar,
  "N between"): that many shades between the two, each threaded on the one inside it, their
  curves tweened from the inner shade's to the outer's by arc length, their numbers part way.
  They follow the two shades live. A new shape, `blend`, and the `set_between` rewrite (also
  the `setBetween` command); inputs can be `@hidden`.
- Tests: the throats step a line plus the fit, the openings step evenly, the rewrite writes,
  replaces and removes them, and a similar cone/bell pair with staggered throats nests with no
  collisions.
- Open: shades of very different heights converge near the top and touch (the collision warning
  shows it); a blend that keeps a minimum gap is a possible next step.


## 2026-12-05: the Champagne glass, the Petal's wings round a glass (Brunos-branch)

- **Champagne glass** template ([glass.md](glass.md)): a straight cylinder with the Petal's wings
  inside, their inner rings closed into the glass's wall; the inside drawn from the bed to the
  top; a bottom spiral on the bed. For the Bambu P1S on the P1P's profile. Built as the Petal
  is: one engine step, the template, an editor in its settings window.
- **`petal_glass`** (`crates/core/src/glass.rs`): every layer the Petal's wing-zone layer as one
  line (its slot and wing loop, heights by angle), two entries, the wing tips overlapping so the
  beads fuse. The Flute: 1,100 layers, ~200,000 points (draft), ~60 g, ~2 h.
- **Editor** (`web/js/glass.js`, on the Petal's handle canvas): the inside in section inside the
  cylinder, red where it moves more than half a line a layer, the drink and its volume, presets
  Flute, Tulip, Coupe, Straight. Tests: `scripts/glass.test.mjs`, the step's in `glass.rs`.
- The ribbed first version (#120, closed) wasn't what the owner meant: the wings themselves were
  to shape the glass.
- Open: a test print (do the fused tips hold liquid, the wings through clear plastic).

## 2026-12-05: light in the Plan; tube bulbs (claude/stoic-rubin-a9kl9m)

- **Light in the Plan** (the rays button): a soft picture of where the bulb's light goes in the
  section, on a dark ground. First made as ray lines (180 rays, mirror bounces): the light after
  a shade looked as hard as the direct light, so redone the same day as many light particles
  added into a grid. 90,000 particles leave the bulb's frosted glass from all over it (a pear and
  a tube alike; the first version had a pear's light from one point, a tube's from several), go
  through a shade in its colour or back off it, spread by the plastic's roughness; their paths
  are added into a grid per how many walls they've met, mirrored, blurred and toned to the screen.
  Worked out in a worker (`web/js/light.worker.js`), batch by batch (about a second on a laptop),
  and again when what it shows changes. Chips show direct light and light after 1, 2, 3+ walls;
  the bar gives where it goes (down, sideways, up, taken). `web/js/light2d.js`, tests in
  `scripts/light.test.mjs`.
- **Tube bulbs:** E27 T30, T38, T45; E14 T20, T25, T20 long, besides the A60 and P45, frosted,
  sizes from makers' datasheets ([rendering.md](rendering.md)). Chosen at the Plan's top (whether
  the light shows or not) and in the Render tab's Light group, kept with the project's colours (in
  its file), shown in the 3D view, the Plan and the render. The Render tab's "Bulb" (lumens) is now
  "Bulb's light".
- Open: 2D only (a fall-off with distance stands in for the third dimension); walls are thin; the
  render's light is a ball at a tube's middle, not along it.

## 2026-12-02: a brim for any print, the Coil's Start group, every template's start checked (start-group)

The owner wanted to tune a print's start himself, in the app, the way other projects allow. Five
templates each build their own brim in the recipe (coat hanger, lamp, lampshade, bend stool,
thread connector); the Coil had none. A general step now does it, `brim(path, lines, width,
layer, flow, extrusion, clear)` ([definition-language.md](definition-language.md)): rings round
any toolpath's first turn, outermost first, printed first as a print aid and joined on. The Coil
uses it in a new **Start** group (brim, its lines, width, layer, flow and extrusion, with the
first-layer settings), the brim on by default. A new check in `templates_tests.rs`: every
template's every part starts on the bed and nothing in its first layers hangs in the bead
simulation (it would have caught the Coil's floating start). Open: the other templates still
build their brims by hand (moving them to the step must keep the approved prints' G-code exactly
as it is, so it's its own change); the bead simulation counts a ring closing onto its own start
as ploughing (every brim ring, flat bottoms), so the check leaves that flag out.

## 2026-12-02: the Coil's first layer can be a flat ring (coil-flat-first-ring)

With the spiral now starting on the bed (#111), the owner's print still began too high: the
opening turn is a wedge from the bed up to a full layer, extruded at a ramp, and a pellet
extruder lags, so the first plastic lands once the nozzle has already climbed. The Coil's first
layer is now a flat ring by default (`start`): one full turn at `first_h` (thinner than the other
layers for more squish onto the bed) and `first_extrusion`, then the spiral from its top, its
opening turn climbing a layer onto the ring while the plastic ramps up at an even speed (steady
start, which hurries the nozzle while the bead is thin, is what left the plastic landing late);
the old start is still there as `start = "ramp"`. The ring's last bead width runs out to nothing
as it closes onto its own start, and the grid test's mark goes slower by as much as its bead is
thicker (it pushed the flow to 280 mm³/s, past the G1's 260). Checked on the owner's own test:
its G-code starts at Z2.5, never goes over 200 mm³/s, and the bead simulation flags nothing.
Test in `coil_tests.rs`.

## 2026-12-02: the Coil's first layer on the bed (coil-start-on-bed)

The owner's first grid-test print started too far from the bed. It did: the Coil's first layer
curve was a layer up, so the opening turn (which climbs from the first curve while the plastic
ramps up) began a layer above the bed and ended two up, the first full bead hanging in the air.
`spiralize` takes the first curve as the bottom, on the bed; the Coil's curves now start at 0.
Test in `coil_tests.rs` (starts on the bed, full plastic one layer up, nothing in the first turns
hanging in the bead simulation). Still open from that print: it under-extrudes overall (the
extrusion multiplier, calibrated from a measured wall: `docs/printers.md`). Also: a lift that adds
up past the lift step's 500 mm (a big lift over a long band of thin layers) now says so in
plain words instead of the step's error.

## 2026-12-02: the Coil's release lifts every layer, not just the first (coil-lift-every-layer)

The owner saw in the preview that the release only lifted at one layer and stopped. It did: the
lift was the same through the whole band, so only the band's first layer sat further from the one
below, and every layer above it was as close to the last as ever (bonded as well as anywhere).
Now the lift grows by `release_lift` every layer of the band, so each released layer is that much
further from the one below and the layers above carry the total on (the lamp's top prints
`release_lift` × its released layers higher). The same for the ladder's and the grid's rows and
the tall test; the switch test can't (half a turn can't climb away from the other half), so it
keeps one lift and loosens by plastic after its first layer. `lift` now takes 0 to 500 mm (it was
0 to 10). Tests in `coil_tests.rs`. Prints made with the old Coil recipe: only the band's first
layer was loosened by lift.

## 2026-12-02: the Coil's grid test (coil-grid-test)

The owner is looking for the bond's sweet spot: layers that hold where fused and come apart
cleanly where released, without the band showing. The ladder changes lift and plastic together;
the new grid test ([coil.md](coil.md), "The adhesion tests") changes the nozzle's lift row by row
up the height and the plastic part by part round each turn, so one print tries every pair, with a
thicker-bead mark where the first part starts and switch early for the pellet extruder's lag.
Tests in `coil_tests.rs`. Open: the first prints (recycled PETG, 9 × 6 mm bead on the Ginger G1).

## 2026-12-01: more detailed profiles: table_graph, and the Coil's zoomable editor (general-manager)

The owner wanted finer control of the Coil's profile. A new general step, `table_graph(rows, x)`
([definition-language.md](definition-language.md)): a smooth graph through a table's rows, each
row smooth (exactly `graph(…, smooth: true)`, so plain tables print as before), a corner
(`[x, y, 1]`) or with its own tangents and arm lengths (`[x, y, 2, …]`, a Bézier between points,
arms at most half the span so it stays a graph). The Coil template reads its sides through it, and
the sketcher's sharp handles now save as corners (they printed smooth before). The Coil's shape
editor ([coil.md](coil.md), "Editors"): stretched or true view, wheel and pinch zoom with pan,
snapping, red where a wall leans past 55°, and per handle Smooth / Corner / Tangents with draggable
arms, split or joined, and the tangent's angle in degrees. The physics reads the same curve
(`tableGraph` in coil-physics.js, checked against the engine's closed forms). Tests in
`blocks_tests.rs`, `coil_tests.rs`, `scripts/coil.test.mjs`. Open: the engine's cubic with longer
arms is found by halving, 60 steps a reading (fine for a lamp, slow for millions).

## 2026-11-30: the Coil project is the sketcher, the adhesion tests are part of it (coil-editors)

The Coil's settings window now draws and simulates like the Coil Sketcher ([coil.md](coil.md),
"Editors"): the two sides of the bend on one canvas with handles (linked or separate, stem Ø,
handle in mm), the released band dragged over it, and under **Mount** the coil settling once
released (standing and tipping, or hanging from cords or rigid fittings) with its readouts. The
physics moved out of the sketcher into `web/js/coil-physics.js`, shared by both, and reads the
shape through the engine's smooth curve. New physics settings in the template (preview only, never
the G-code); the sketcher's **Save for EasyCAD** fills them. The separate Coil adhesion test
template is gone: `piece` prints the lamp or the ladder, switch or tall test, on a cylinder as wide
as the lamp's stem (switch and tall with the lamp's own band settings). Tests: `coil_tests.rs`
(the tests through `piece`), `scripts/coil.test.mjs` (in CI). Open: a soft pendant takes a while to
settle in the page.

## 2026-11-30: the coil lamp: sketcher, template and adhesion test (coil-lamp)

The owner's coil lamps ([coil.md](coil.md)): a vase printed as one spiral with a band of weakly
bonded layers that come apart after printing. Three pieces: the **Coil Sketcher**
(`web/coil-sketcher/`, a Claude artifact moved in as one HTML file, three.js from `web/vendor/`;
**Save for EasyCAD** fills the Coil template with its design), the **Coil** template (two-sided
profile, each turn a circle leaning toward the wider side, the band printed through `lift` and
`adjust`) and the **Coil adhesion test** (ladder, switch, tall). Both templates are in the app's
list (and the smoke test's). Tests in `coil_tests.rs` (spiral with no seam, the band's lift and
extrusion, the lean, the ladder's bands, every test mode, the sketcher's settings exist). Needs
the `lift` step (its own pull request). Open: corners print smooth; the sketcher's physics waits
for the test prints' numbers.

## 2026-11-30: `lift`, a Z gap by zone (coil-lift-step)

A new general toolpath step, `lift(path, z)`: every point raised by `z` mm (0 to 10; a field is
read at each point where it was), each move's extrusion left as it was. The same bead laid from
higher up is squeezed less onto the layer below and bonds more weakly: the coil lamp's released
layers (`docs/coil.md`, in its own pull request) print through a band of it. `move` with
fields stays blocked on toolpaths (layers stay level); `lift` is the one way to raise part of a
turn. Tests: points and extrusion (`lift_raises_points_and_keeps_extrusion`) and the G-code
(`a_lifted_band_prints_higher_with_the_same_extrusion_per_mm`: every Z 0.4 higher, every E the
same). No wasm toolchain in this session: the web build and the approved prints run on the pull
request. Open: a lead for pellet lag (switch a zone a little early along the path) is still done
by hand in the field.

## 2026-11-29: the Thread pendant is the Petal, drawn with the sketcher's editors (Brunos-branch)

Renamed everywhere: `web/templates/petal.easycad` (`project "Petal"`, exports `petal.step`), the
app's template list, `docs/petal.md`, tests and docs; old project files (`project "Thread
pendant"`) still open as Petals (`isPetalProject`). In a Petal's settings window the shape, the
wing curve and the wing path are now the sketcher's editors (`web/js/petal.js`, through a new
`custom` option of `renderSettings`): silhouette with handles, corners, presets and the globe,
widest Ø and the selected handle in mm, the wing path to true scale with its steep parts red. The
print settings and printing are as before. Tests: `scripts/petal.test.mjs` (curves, globe,
presets, old names); the editors checked in headless Chrome on a stand-in settings window, not in
the full app (no wasm toolchain in that session): the smoke test runs on the pull request.
Open: the sketcher's floor lamp, linear pendant and screw part don't print yet (engine steps).

## 2026-11-29: a preview site for Brunos-branch (Brunos-branch)

`.github/workflows/preview.yml`: every push to `Brunos-branch` builds the web app (as `ci.yml`
does, without the tests) and publishes it to a second repository's Pages site, by default
`jasperkrebs/easycad-preview`, so changes can be tried before a pull request into `main`
([preview.md](preview.md)). The live site and `main` are untouched. Open: needs the preview
repository and the `PREVIEW_TOKEN` secret set up once by the owner.

## 2026-11-29: the Thread Lampshade Sketcher in the repo (Brunos-branch)

The sketcher (the Claude artifact the Thread pendant reads settings from) is now part of the repo
as one self-contained page, `web/sketcher/index.html` ([sketcher.md](sketcher.md)): pendant, floor
lamp and linear pendant, wings threading onto the socket, true-helix Z, globe and wing-path
editors, full assembly export. Changed from the artifact: three.js from `web/vendor/three/` (was a
CDN), no Google Fonts, ordinary browser downloads outside claude.ai. Checked in headless Chrome
against the vendored three.js 0.186: all three lamp types build, settings and export download
(zip about 24 MB for the default pendant). Open: not linked from the app or cached by the service
worker; no automated test of its own.

## 2026-12-05: pedestal table: corner bulbs as drops, blending into the arms (recipe-developer)

The owner wanted the corner bulbs symmetric and shaped like a drop, and where they run into the
arms' fillets, the two blended smoothly instead (it replaces a version that cut the bulb's lead
on the short sides). Each bulb is now a round end (`corner_loop`, its circle through the corner,
middle on the diagonal) with fillets into both sides (`corner_fillet`, a share of its radius,
100 %), all arcs tangent to each other. Where an arm's corner and a bulb's fillet would overlap,
both shrink by the same share λ until they meet on the side (λ c + √(R² − a² + 2 λ f (R + a)) =
D, solved in closed form), worked out per layer from the tube's opening: the base loop is drawn
at the bed's λ and the layers' `move` redraws the corners (the arms' scaled about their own
corner, the bulbs' points kept at their share of the way round). Tests:
`the_leg_corners_can_be_bulbed` (a symmetric drop, no turn over 20°),
`the_bulbs_give_way_to_the_arms` (the owner's pd3: no crossings, no turn over 25°, every
layer). Open: a print.

## 2026-12-05: pedestal table ships the owner's table (recipe-developer)

The template's defaults are now the owner's project file pd2 (118 × 100 leg, 1 mm fit, lower
foot and top mount, drawn height and tube curves, fillets, 10 mm screws, 250 mm³/s, a 90 mm
seam climb) with 8 mm corner bulbs. One change from the file: screws 18 mm in, not 20, where the
49 mm tube opened the faces over them (the template's warning). The tests keep measuring the
earlier table, set in their `base()`; a new `the_shipped_table_prints_clean`. Open: a print.

## 2026-12-05: pedestal table: bulbs round the leg's corners (recipe-developer)

The owner's prints dragged the bead in at the leg's corners (a sharp 90° turn), and the wood
can't take a fillet. "Bulb round each corner" (radius, 0: off): the line leaves the side before
the corner ("Leaves the side this far before the corner", 0: twice the radius), swings out on
an S-curve, rounds the corner on a quarter circle of that radius about it and swings back onto
the next side: no sharp turn, no crossing (the owner's drawing; it replaces a crossing
three-quarter loop that came first). The corner is left rounded; the faces still lie on the
wood. The bulbs stay at the leg's height and out of the tube's way. Test:
`the_leg_corners_can_be_bulbed`. Open: a print to set the radius and lead.

## 2026-12-04: pedestal table: layers that climb only at the seam (recipe-developer)

`spiralize(seam_ramp: mm)`: each turn level, climbing to the next layer only over that stretch
after the seam, along an S-curve (the moves there cut into sixteenths of it, the same cuts in
every layer). The pedestal table uses it (60 mm), each part's seam movable round its loop. The
closing stretch, too, only covers the ramp, its plastic fading out over it (the owner saw the
top ramp down over a whole turn). Tests:
`spiralize_can_climb_at_the_seam_only`, `layers_climb_only_at_the_seam`.

## 2026-12-04: lamp: a shade closed at its start; the project's own ports (recipe-developer)

- `start_closed` and `cable_hole` on the shade: a disc over the start's end, printed first, a
  hole for the cable; the shade a pitch up on it (the owner's standing lamp: tube bulb in the
  stem, cable out of the top). Test: `a_shade_can_be_closed_at_its_start`.
- Language: `port` may stand outside a component (the project's own, no part); the Plan's add
  buttons take such ports. Test: `the_project_can_have_its_own_ports`.
- Collision check: beads compared by their middles (half their height under the nozzle as
  printed, a first turn's as thin as the nozzle is high), so parts shown turned over that only
  touch pass. Test: `turned_over_parts_that_only_touch_pass`.
- Removed `crates/core/.0.gcode` and `.1.gcode`, scratch output committed by mistake on 30 Nov.
- Then, the owner's answer (holder at the top, bulb hanging down): on the socket, the first
  shade's `along` moves the holder back inside its straight start (the shade stays); thread
  past the start's end is the `socket_out` port for another shade. The view places the holder
  from the shade's own `start_out` port. Tests: `the_holder_slides_inside_the_first_shades_start`,
  fixture tests for the holder's place.

## 2026-12-01: coat hanger: rounded hooks (recipe-developer)

`spikes` gained `base_fillet` and `tip_fillet` (arcs round the staple's corners, a point every
15°, smaller where there's no room): the wall's corners at the wall's speed, the tip's at the
tip's, the legs at theirs. The coat hanger's "Fillet where a hook leaves and rejoins the wall"
(3 mm) and "Tip rounding" (100 %: a round tip, half the hook's width) use them; no slower to
evaluate. Tests: `spikes_leave_the_wall_and_come_back` (rounded part), `hooks_are_rounded_as_they_ship`;
the staple-shape tests set the fillets to 0.

## 2026-11-30: coat hanger: pockets only as deep as needed (recipe-developer)

"How far in from the back" (mm, 0: all the way, as before): the pocket's far side sits that far
in from the back wall, capped against the front wall (a warning past it), so a shallow slot is
enough for the wall hook. Test: `pockets_go_in_only_as_far_as_set`.

## 2026-11-30: pedestal table: height curves, hollow arms (recipe-developer)

The arms' height along their length follows a drawn curve (one per part, or the foot's for both),
and the foot's arms open into a tube (a drawn opening curve up the height, fully open along the
arm up to a share of it, then closing into the tip; opening from the chamfer's end, so the
leg's faces and screws stay covered), sliced along the wall with overhang pacing
(`contour(across, flat_top)`, the usual 86 % / 0.85 / 73°). Engine: `graph(level: false)` reads a
curve exactly as the app's graph editor draws it (the smooth graph was level at both ends, so a
drawn "fast then flat" curve printed differently). Tests: `the_foots_arms_open_into_a_tube`,
`overhangs_get_closer_layers`, `the_height_curves_shape_the_top`, `a_drawn_graph_is_the_editors_curve`.
Then the owner saw kinks where the tube closes: `contour(across)` paced each line on its own,
so neighbouring lines' layers stepped apart. Now every layer is the same share of the way up
every line, paced by height from the tube's steepest lean (the same rule), the slope along an arm
even from move to move (test: `the_layers_run_smoothly_along_the_arms`).
Then the owner asked for the line to leave the leg straight into the tube (no detour to the
arm's middle and out), the chamfer 0 by default and, when set, running along the curved edge
where face and tube meet (the same size all the way up). The face opens with the tube again, so
a warning catches a screw hole in the opening, and the faces with four screws are now left and
right (the two half way up, where the tube is widest, sit further from the arm on the front
and back). Test: `the_line_leaves_the_leg_straight_into_the_tube`.
A fillet where the lines meet the tip ring (each part; redrawn every layer for that layer's ring,
so it stays smooth as the hole closes; test: `the_lines_can_meet_the_tip_ring_with_a_fillet`).
A fillet as well as a chamfer where the arms leave the leg (`Corner shape`, each part; test:
`the_arms_corner_can_be_a_fillet`). And tip holes only as deep as drilled: from the flat side up to a set depth (each part its own,
30 mm), then closing smoothly to a solid round end at the top, or all the way through (test:
`tip_holes_go_as_deep_as_set_then_close`).
Open: the tube's defaults (60 mm, half way) are guesses until a print.

## 2026-11-29: coat hanger: hooks closed onto the wall, slower corners (recipe-developer)

After a print: the hooks' ends kept dragging out, and the rounded corners pulled the bead in.
`spikes` gained `close` (the way back ends where the way out left the wall, then the wall carries
on over the skipped stretch); the template's "Back in where it left the wall" uses it, on by
default. "Flow round the corners" (mm³/s, 0: the wall's) slows the moves on the corners' arcs.
Pressure advance stays 0 in vase mode. Test: `hooks_end_where_they_left_and_corners_go_slower`.
Then `close` became a number (0 to 1; `true` still means 1) and the toggle a percentage, "Back in"
(100 %: where it left; 0 %: a hook's width on; between for part of the way).
Then `accelerate(decelerate: true)` (`accelerate_both`): also eases down into slower moves, each
place's speed the lowest of its own, what it can reach from the slow places before it and what it
can still slow down from to those after it, in 8 steps a move; the template's "Slow down into slow
parts too" (on; only with a speed-up above 0). Then the owner asked for its own rate:
`decelerate` takes mm/s² (`true`: the same), `acceleration` may then be 0 (up at once), and the
template's toggle became "Slow-down into slow parts (mm/s²; 0: at once)". And the corner flow
now covers every bend, not just the four corners (the pockets' curves ran at full speed): new
step `slow_bends(path, speed, radius)` (no faster than `speed` where the path bends tighter than
`radius`; slower moves keep theirs), "Flow where the wall bends" with "Bends tighter than this
radius count" (150 mm). Test: `every_bend_goes_slower_not_just_the_corners`. Tests: `accelerate_both_eases_in_and_out`,
`it_eases_into_and_out_of_the_corners`.
Open: the owner's print to set the corner flow.

## 2026-11-29: turn the print on the bed (recipe-developer)

The owner's G1 fan blows harder in front of the nozzle than behind it. A new printer setting,
"Turn the print on the bed" (`rotation` in the profile, degrees counter-clockwise about the recipe
origin), turns the whole G-code before it is written (`gcode::write`), so 180° puts the print's
front at the back. The bed check (engine and Print tab) and the view's bed turn with it; saved
with the printer settings in a project file. Not for the robot (its program is planned in the
cell). Test: `the_print_can_be_turned_on_the_bed`.

## 2026-11-28: the Pedestal table template; `skip` (recipe-developer)

A wooden top on one wooden post, joined by two printed parts, all shown assembled
([pedestal-table.md](pedestal-table.md)): a foot (four arms from the leg's sides) and a top mount
(four arms from its corners to a square of tabletop holes), each one line in vase mode round the
leg, out each arm as two lines, round a tip ring for a heat-set insert and back; chamfers where
the arms leave; layers that thin along the arms (the tips lower than the leg, each move extruded
for its own layer); screw holes into the leg (four on two faces, two on the others). New engine
step `skip(path, where)`: the line travels across a field's zone (the holes), cut at its edges.
Exports, all in the assembly's coordinates: the wood as STEP, each printed part as an STL of its
beads (new step `beads(path)`: each run of printing moves a tube of its bead's cross-section; a
placed part's beads where it's shown), and everything as one STL. Open: one file mixing STEP
solids and meshes, with named objects (OBJ, or Rhino's 3dm), and Booleans for the holes.
Open: the defaults are guesses until the owner has clicked through it and printed one.

## 2026-11-28: bead centreline export, and the Mosso lamp's handover for the robot cell (general-manager)

Projects now go to the KUKA cell as a toolpath, not a program: the cell's owner plans the arm
with his own pipeline and current cell model (`docs/printers.md`, "Bead centreline"). The engine
writes each part's bead centreline as JSON (`beads.rs`, `files::Which::Beads`, `exportFile`'s
`"beads:n"`): points in print order with up the wall, the bead, flow, speed, turn, and the
settings. First package: `robot-prints/Mosso_Lamp_300/` (the owner's lamp: `main` with a
double-sided E27 thread, and a Ø300 `cone` screwed onto its outside). Its `rebuild.mjs` rebuilds
both parts and a thread fit test (each thread plus 5 mm) with any setting changed, so the cell
can tune `fit` (on the diameter) and `joint_fit` (on the radius) itself; it ships with `steady`
off (the first turn ramps its flow at the wall's speed, as the cell's globe does).
`fit=1.5 line=4.5` matches the cell's proven E27 throat (centreline Ø46.0, bore Ø41.5).
Open: no button for it in the app yet (the package's script is the way in); the cell hasn't
printed the fit test.

## 2026-11-28: the view colours each move in its own colour (recipe-developer)

Coloured by speed (or flow, width, layer), the view blended each colour into the next point's,
so a long move after a slow one (the wall after a coat hanger's hook) showed as a slow fade over
its whole length, as long as the move: it looked like an acceleration of a different length after
every hook. The G-code had none (a jump to the wall's speed, or with `accelerate` the same short
ramp every time). Lines and beads now draw each move in one colour, its own
(`web/js/viewport.js`: `moveColors`, a second ring where the colour changes).

## 2026-11-28: the Coat hanger template (recipe-developer)

EasyGCode's coat hanger, simpler, as the owner asked ([coat-hanger.md](coat-hanger.md)): a rounded
rectangle in vase mode, hooks (EasyGCode's spikes) on the front's flat stretch only (free ends,
bottom and top in mm), two hanging pockets on the back (distance between them, gap, pocket, start
layer, blend layers), flows in mm³/s for the wall, the hooks (out, along, in), the bridges, the
blend's slow parts and the brim; speed-up after slow parts; clockwise or counter-clockwise.
Defaults: the owner's first file; the second file's settings (hooks with their own bead, tilt,
acceleration, the blend slowed above 1°) all work.

- Engine (the owner's leave to do general steps): `vase_turns` (each turn its own shape, climbing a
  layer by its own length; the pocket layer appears at once); `spikes` gained `bead_width` and
  `bead_layer`, and sticks out level (it lost a hair on a rising spiral); `scatter`'s spacing
  pass is now EasyGCode's exactly (pushes added up a round, stopping early), tested against its
  output.
- The app opens a template with the printer settings it carries (a `#~ printer` line, as a
  project file's); the coat hanger carries the owner's G1 settings for it.
- Checked against EasyGCode's G-code for both files: plain layers command for command, the
  pockets' moves the same, the blend within 0.33 mm, the bridges' 218 slow moves the same, the
  hooks' staples and feeds the same. Tests: `coat_hanger_tests.rs`, `vase_turns_print_each_turn_as_drawn`,
  `relaxed_points_are_easygcodes`.
- Open: print it; then an approved print.

## 2026-11-30: the coat hanger rendered as it hangs (claude/lampshade-light-render-wcvx6x)

- Render tab → Room → **Turned over** (180°, the front still the front): a general setting, no
  new Prepare. Projects can have render defaults of their own (`PROJECT_RENDER`, `renderFor`):
  the coat hanger starts turned over, the wall touching its back, the light off.
- A project without a socket (no bulb) is lit by the room round it even with "Light on".
- Tests: `scripts/fixture.test.mjs` (the defaults), `scripts/render-test.cjs` (scene
  `coat-hanger`).

## 2026-11-28: the batch's pictures don't depend on the browser's downloads (claude/lampshade-light-render-wcvx6x)

- An agent's overnight batch saved only its first picture: Chrome lets a page download one file
  by itself and asks about more; unanswered, it blocked the rest (and the PNG button). Now Batch
  render asks for a folder first where the browser can (Chrome on a computer: File System
  Access) and writes the pictures into a folder for the batch; and every picture is kept in
  IndexedDB as it's made, **Download all** giving them as one zip (`zipFiles`, stored, in
  `web/js/batch.js`).
- Tests: `scripts/fixture.test.mjs` (the zip, read back by Python), `scripts/render-test.cjs`
  (a picked folder stood in for; Download all).

## 2026-11-28: the Render keeps its picture; batch setups open and move (claude/lampshade-light-render-wcvx6x)

- A picture is held until let go (New view, Preview, Render, Prepare, the views, Fit, Batch
  render; asked first when it took a minute or more and isn't saved): settings changed meanwhile
  wait ("settings changed", Preview and Render ringed), the denoiser's apply at once, the view
  moves and zooms the picture, a resized window keeps it. `render.js` `pendingSettings`,
  `discard()`; `app.js` `letPictureGo`, `wirePictureView`.
- Batch: a setup clicked opens it (asked) to change it; saving under its name asks to overwrite
  it; ↑ ↓ move setups (`order`).
- A GPU reset says what the GPU was doing (the owner's Mac resets even on simple renders: to be
  told what trips it).
- Tests: `scripts/fixture.test.mjs` (the batch's order), `scripts/render-test.cjs` (held through
  a setting, a drag and the wheel; New view).

## 2026-11-28: a kinder denoiser; the batch plan in the project file (claude/lampshade-light-render-wcvx6x)

- Fixed: the denoise strength cleared the picture again (the renderer didn't keep where the
  camera was moved, so every change looked like a new camera). Strength and the new detail
  setting re-blend at once again.
- The denoiser: fireflies brought down before the network (they made blotches and a brighter
  picture); **Detailed** (the large Open Image Denoise network, 7.7 MB, the default) or
  **Fast**; **Denoise: detail kept** adds back what the network took away, smoothed
  (`web/js/denoise-prep.js`).
- The project file keeps the Render's batch plan (`#~ batch`: setups without beads, made again
  from their recipes on the computer that opens it).
- Tests: `scripts/fixture.test.mjs` (fireflies, detail, the plan), `scripts/render-test.cjs`
  (the plan through a saved file, rendered from it).

## 2026-11-27: the Render's batch; the view buttons snap its camera (claude/lampshade-light-render-wcvx6x)

- Render tab → **Batch**: save the current settings (camera too) and the project as it is as a
  named setup; **Batch render** prepares, renders, downloads (as rendered and denoised) each in
  turn. Setups in IndexedDB (`web/js/batch.js`); Wake Lock keeps the screen on; a GPU reset
  retries a setup once. `docs/rendering.md` "The batch".
- The view toolbar's 3D / Front / Side / Top (and Fit) work in the Render view: they snap the
  render's camera (a new straight-down **Top** view). 
- Tests: `scripts/fixture.test.mjs` (names), `scripts/render-test.cjs` (two setups, Top snapped,
  four downloads).
- Open: the batch isn't a command (the render isn't one yet); the agent can't fill it.

## 2026-11-27: the Render on a Mac learns from its GPU resets (claude/lampshade-light-render-wcvx6x)

- The owner's Mac reset its GPU even in Previews. On a Mac only, each reset during a render
  makes the pieces of GPU work 4 × smaller from then on (stored in the browser), each finished
  picture × 0.85 larger again, up to 32 × 32 tiles a sample. Other computers (the Lenovo)
  unchanged. Not tried on a Mac yet.

## 2026-11-27: the Render's wall just behind the lamp (claude/lampshade-light-render-wcvx6x)

- Render tab → Room → **Wall measured from**: the lamp's axis (as before) or its back (20 mm
  behind it when chosen). Through the axis the bulb's light skims the wall and the shade's cut
  edge throws a fan of streaks (the owner's woven pattern); just behind, the shade's light falls
  across the wall.
- Open: a haze through the lamp's middle, to show its light as beams for a datasheet section.
- Fixed: a clear shade sliced along the surface rendered black (the owner's black.easycad):
  `touching` looked for the next turn straight up, not along the bead's up, so on a sloping
  wall no turn sat on another and the light was trapped in each turn. (Not black in the
  headless test before or after, so the owner's black came from their GPU: the flat faces'
  split points are now kept a hair inside the faces, no faces of no size, whose missing
  normal can come out NaN, a black pixel, on some GPUs. To be checked on the owner's Mac.)

## 2026-11-26: the Render's bulb has a size; sloping walls without clear strips (claude/lampshade-light-render-wcvx6x)

- **Light size** (Render tab → Light, 100 % by default): the bulb's light comes from a sphere the
  size of its glass, not a point, so the shade's layer lines and patterns blur on the wall as
  they would in a room (0 %: a clear bulb, sharp). A patch in the vendored path tracer gives its
  point lights a radius (README.txt there).
- **Sloping walls:** of a bead's flat top, only the part the next turn covers goes inside the
  wall (`touching` gives where the turns above and below sit; `beadGeometry`'s `cover` splits
  the flat faces there). The uncovered strips had been clear, smooth windows: a fillet near the
  bulb glowed (the owner's ripple_on_wall). Sliced along the surface it never showed.
- Tests: `scripts/fixture.test.mjs` (where the turns sit on a sloping wall).

## 2026-11-25: the Render's wall can cut through the lamp (claude/lampshade-light-render-wcvx6x)

- Render tab → Room → Wall distance goes down to −500 mm: 0 cuts through the lamp's axis, a
  section that shows how the light leaves the shade (for a datasheet's side view). When the wall
  cuts the bulb, the point light moves to the bulb's half in front of the wall.
- Tests: `scripts/fixture.test.mjs` (negative distances kept), render-test scene `wall-through`.
- Open: a batch renderer (project file + shot list → PNGs) and a datasheet page, to run on a
  computer with a GPU; evaluated, not built.

## 2026-11-24: the Nutcracker printed; recycled PETG on the G1 (general-manager)

The owner finished the Nutcracker in recycled PETG from the recycling factory with a 3 mm
nozzle, and wrote down what it taught. In [printers.md](printers.md) ("What the owner's prints
taught"): flow 100–150 mm³/s (under 100 under-extrudes, over 150 the screw skips), zones about
200/220/230 °C, extrusion multiplier about 0.75–0.8 at a rotation distance of 456 mm³, "smooth
flow"; the bottom layers print fine, then the walls get inconsistent, probably heat building up
(a better fan may help).

Open: the thread's fit between the cap and the key wasn't tuned far enough; the heat (more fan by
height, or several parts at once); maybe a material preset for this PETG, with its flow window
as a check.

## 2026-11-24: "the proxy refused the password" when it was the key (general-manager)

**Why:** the owner's AI settings said "Password saved and accepted by the proxy" while the chat
said "The proxy refused the password". The check only tested the password; a chat message goes
on to the Claude API with the proxy's key, and when Claude refused that key (401), the proxy
passed the 401 through, which the app reads as a wrong password. Likely why it "worked for a
day" after each change: changes made in Cloudflare are overwritten from the GitHub secrets by
the next deploy from `main`.

- `agent-proxy/worker.js`: the Claude API refusing the key is a 424 `api_key_refused` naming
  the secret to replace; `/check` also checks the key (listing one model, free).
- `web/js/chat.js`: says which one failed, in the chat and in AI settings.
- `docs/api-key.md`, `agent-proxy/README.md`: change the secrets in GitHub only; what to do
  when the key is refused.

## 2026-11-24: the patterns' fade in and fade out set on their own (recipe-developer)

**Why:** the owner: sometimes a fade in but no fade out, or the other way round.

- `Fade in over` and `Fade out over` (Lampshade and the Lamp's shades) replace `Fade in and out
  over`; 0: none (full depth from the start, or to the end). Both on the Pattern mark. Tested
  both ways. (A project saved with the old `pattern_fade` setting loses it: both fades 20 mm.)

## 2026-11-23: quicker checks, approved prints, printer settings in the file (general-manager)

**Why:** the owner asked: a small recipe change shouldn't wait for the browser smoke test;
new projects shouldn't have to match EasyGCode; and a project file should keep the printer's
settings.

- **Checks by change** (`CLAUDE.md`, "Which checks a change needs"): `templates_tests.rs` opens
  and prints every template (G-code for every part, every export) in about a second; CI's
  smoke test now runs only when the app changes (`web/` but not only `web/templates/`). A node
  test checks the app's template list against the template files.
- **G-code safety, new rule** (`CLAUDE.md`): EasyGCode's golden tests stay for the basics
  (start/end blocks, extrusion, flow, the spirals) at EasyGCode's own settings; new steps don't
  have to match EasyGCode or need a hand-checked fixture. **Approved prints**
  (`fixtures/prints/`, `scripts/prints.test.mjs`, in CI): a project file the owner printed and
  its G-code, which the engine must keep making exactly; `UPDATE_PRINTS=1` writes a meant
  change, with the owner's OK. The feature builder may not touch them. First one: **test 8**.
- **Printer settings belong to the project** (the owner: "the printer needs to just save in the
  easycad file"): Save writes a `#~ printer {…}` line (every Print tab setting by key); Open
  uses it, checked and kept in range as in the Print tab (`print.js`: `settingsOf`,
  `profileFrom`). Nothing is kept per device any more: a new project from a template starts from
  the printer's defaults; the project left open keeps its settings over a reload (they're saved
  with it). A project left open from before takes the settings the device had, once.

Open: test 8's approved print uses the P1P's default printer settings (made from the test 7
file); save it again from the app with the real ones and replace `fixtures/prints/test-8.*`.

## 2026-11-23 (later): the key: no squeezed layer, overhangs squish, straight parts don't (recipe-developer)

**Why:** the owner's picture: a gap where the key's tube meets the flattening; and the
point-by-point pacing "just adds an extra layer": the overhangs should squish, the straight
parts stand the full layer, non-planar is fine.

- **The gap:** the tube above an 8 mm fillet wasn't whole layers, so it was stretched to end at
  90.5 mm while the flattening started at 90: one 1.9–2.1 mm layer. The fillets are on whole
  layers now (cap and key): 2.5 mm straight on. Tested.
- **Per point, honestly:** one spiral has the same turns everywhere, so the first version scaled
  every point's steps to end flat: all about the same. Now `contour(…, across: true)` gives each
  line its own steps (straight: the layer), its count the least needing line's; the leaning
  lines end short of the top (`flat_top: true`: level, the others making it up only where the
  surface leans). The key slices the flattening and the handle together: sides 2.24 mm, ends 2.44
  in the middle; the handle's top edge 4.2 mm lower at the sides (8.9 at strength 100 %, steep 0).
  `Flattening: the handle's top`: uneven (default) or flat. Unit- and template-tested; a sweep of
  648 combinations clean.

## 2026-11-23: the key's flattening paced point by point; the G1's start-block settings (recipe-developer)

**Why:** the owner: on the key, the walls that overhang sag and the rest prints fine; compensate
each point of the layer, not the whole layer (a little non-planar is fine). And more Ginger
settings (the mixing stepper's rotation distance and so on) to change its start G-code.

- **`contour(…, across: true)`** (engine, `Surface::contour_across`): each line of the surface
  (point j of every section) paced by its own lean, sampled 8 times a section; every line takes
  as many layers as the line needing most (rounded), its steps scaled to fit: flat at the bottom
  and top sections, leaning between. Unit-tested.
- **The key's flattening** uses it, with its own `Flattening: strength` (86 %). With the shared
  steep curve the sides get 2.24 mm in the middle, the ends 2.32, both 2.5 at either end;
  100 % with steep 0: about 2.0 at the sides. Tested; the threads are still exactly the pitch.
- **The G1** (`gcode.rs`, Print tab): screw and mixing stepper rotation distances, mixing
  multiplier, purge length and speed, parking purge layer height and speed, pressure advance
  smooth time: EasyGCode's values by default (golden G-code unchanged), ranges checked. Tested.

- **The handle's walls touch** whatever the line: its thickness was 12 mm (two 6 mm lines), so
  with a 5 mm line they stayed 2 mm apart (the owner's picture). 0, now the default, is solid:
  a line apart centre to centre. Tested at 5, 6 and 8 mm.

Open: a test print of the key (does the per-point pacing hold the sides; how much strength).

## 2026-11-23: Nutcracker: spokes as long as they can be, or a spiral (recipe-developer)

**Why:** the owner: more than 4 spokes ran into each other in the middle, fewer didn't meet; 1
should run across to the opposite wall, 2 meet tip to tip, 3 like the Mercedes star, more get
shorter. And, instead of spokes, the bottom's spiral again on top, the other way round, in to the
middle and back out between, into the wall, in one line.

- **Spoke length** (`spokes`, `inner` 0): c = w / sin(180°/n) from the axis (bands two lines wide,
  rounded ends, just touching); one spoke: across, a bead off the opposite wall. 4 moves from
  1.25w to 1.41w (its tips overlapped a little). Drawn from above for 1–12 and tested (1, 2, 3, 4, 6).
- **`spiral_tie(path, height, width, count, layer)`** (new step): rings a line apart, in against
  the wall's way, round in the middle, out between them, all ring changes in one window next to
  where it goes in, the last onto the wall carrying straight on. A first try (a steady spiral, 2
  lines a turn) left a crescent against the wall; rings fixed it. Unit- and template-tested.
- `Cap/Key: tied to the wall by` (spokes, spiral); `how many, on top of each other` for both.
- `spokes` takes `layers`/`layer` (one step for stacked crosses: five chained steps copied the
  path five times and ran out of points on a 300 mm cap with 1 mm lines); a count of 0 passes the
  path through. A sweep (thread 20–300 mm, line 1–12 mm, 1–12 spokes, 1 and 5 stacked, both ties):
  no errors; where there's no room, it says how many were left out.

Open: a test print of both.


## 2026-11-23: test 8 is every template's overhang default (general-manager)

**Why:** the owner's test 8 (strength 86 %, steep 0.85, pivot 73°; the Bambu with a 0.8 mm
nozzle, E14, 5 mm line, flow 15) printed very well, and the owner asked for it as the default in
every project with overhang compensation, and to call it "test 8" from now on. Done on the
owner's word in the recipe developer's files.

- Defaults `strength`/`pace` 100 → 86 %, `steep` 0 → 0.85, `pivot` 45 → 73° in the Lampshade,
  the Lamp, the Thread pendant, the Nutcracker, the vessel and the salt shaker.
- The golden tests compare with EasyGCode at EasyGCode's compensation (full strength, no steep
  curve): `as_easygcode` and the smoke test set those along with the rest of EasyGCode's setup;
  the fixtures are unchanged. Three recipe tests that measure the even, full compensation pin
  it (`strength: 100`, `steep: 0`).
- New projects from a template start at test 8; a saved `.easycad` file keeps the values written
  in it.

## 2026-11-23: Nutcracker: stacked crosses, spokes per part (recipe-developer)

**Why:** the owner: several crosses printed on top of each other, set for the cap (bottom) and
the key (top) each, and each part's own number of spokes.

- `Cap: spokes`, `Cap: crosses on top of each other`, `Key: spokes`, `Key: crosses on top of each
  other` (up to 5) replace `Spokes on the bottom`. Each further cross is a layer up, flat on the
  one below.
- **`spokes(…, angle)`** (engine): the first spoke where the path next passes that angle, so
  crosses at several heights stack spoke over spoke; the nutcracker's all start at the seam (+Y).
  Without it, as before. Unit-tested (two crosses at 45°) and in `nutcracker_tests.rs`.

Open: a test print.

## 2026-11-22: Patterns on the Lamp's and the Lampshade's sections (recipe-developer)

**Why:** the owner: tap sections in the Plan and put a pattern on them, one pattern running
through all the picked sections, fading in and out along the surface; first a sine wave in and
out, matching up into rails, or woven.

- **Pattern** group in the Lampshade and the Lamp's shade: a switch per section (start/throat,
  fillet, shade, end fillet, straight end/lip), waves a turn, rails or woven (half a wave more a
  turn), depth, fade length along the surface. Off as it ships: the G-code is unchanged (golden
  tests). On the thread (start, the Lamp's straight end) it warns the thread is gone.
- **The Plan:** a mark with on/off settings gets its own bar (its name leads to the settings,
  its switches as chips, done); `@mark` keeps the section switches off the shade's own bar. A
  **Pattern** mark beside the patterned sections leads to the pattern's settings.
- **`wave`** (engine, with the owner's leave): an amplitude of 0 leaves the path as it is, and
  only the moves the wave reaches are split, by how far round each turns (the shade's spiral has
  no fixed count a turn, so every move was split 12 × count times: the Lamp's sphere ran out of
  points). Unit-tested.
- Tests: `patterns_tests.rs` (5), the `wave` test, the smoke test's Plan section.

Open: a test print; more patterns. See [patterns.md](patterns.md). Noticed, not from this change:
`scripts/request-test.cjs` stops at its line 144 (no "Send to be built" button), the same without it.

## 2026-11-22: Nutcracker: a cross on each bottom, overhang compensation, exact threads (recipe-developer)

**Why:** the owner: overhang compensation for the fillets, and strong bottoms: after the bottom's
spiral and a layer up the fillet, the line should run in to the middle and back, 4 times, a cross.

- **`spokes(path, height, count, width, inner)`** (new step, `toolpath_ops.rs`; general manager's
  area, the owner's leave): from where a path round the Z axis first reaches `height`, `count`
  spokes spread over the turn after, each in to near the axis and back out (legs a line apart, a
  half circle round), flat at `height`, the bit of wall between the legs left out. Unit-tested on a
  helix. In the nutcracker at two layers up, 4 by default ("Spokes on the bottom", 0: none).
- **Overhangs** group (as the Lampshade's): compensation by layer height, a field of z from the
  fillets' quarter circles and the flattening's slope; replaces "Closer layers on overhangs".
- **Exact threads:** `contour` with a varying layer fitted its steps to the whole height, so the
  threads came out 2.474 and 2.478 mm a turn (cap, key); each part is now sliced in pieces (fillet
  and flattening compensated, threaded tube and handle at the pitch): exactly 2.5 (tested).
- From the sweep: a handle can't be narrower than it's thick, and a flattening is lengthened to
  stay under about 70° (shorter, its layers couldn't stack); both tested.

Open: a test print. Noticed, not from this change: a long fuzz round (FUZZ_CASES=800) finds a
damaged copy of `fixtures/recipes/sphere-robot.easycad` taking 29 s (the same on `main`).

## 2026-11-24 (later): taken apart, socket on top and bulb at the bottom; the thread all along (claude/lampshade-light-render-wcvx6x)

- **Taken apart, top to bottom: socket, shades, bulb** (the owner's Mosso lamp: socket, the
  cone, the main shade, the bulb). The socket went up only past the shade it sat in, the bulb
  stayed in it. Now the socket goes up until its face is 20 mm above the highest shade, and the
  bulb unscrews and goes down until its cap is 20 mm below the lowest, from where the shades are
  taken apart to (`fixtureTakenOut` with `partsExtent`; `bulbDrop` moves the bulb off the
  socket in the 3D view, the Plan and the render, its light with it).
- **The socket's thread runs the whole body**, edge to edge, fading over half a turn: a shade's
  straight start can sit anywhere along it.
- **The bulb shows through a shade:** seen through a rough see-through shade (the owner's
  Thread pendant, 5 % PLA), the bulb was missing: the path tracer flags a ray after a rough
  bounce as a "shadow ray" at random, and shadow rays skip what casts no shadow (the bulb: its
  light inside must get out), so the camera's view through the shade passed through the bulb to
  the background (transparent: on a dark background a hole). One line changed in the vendored
  path tracer (`web/vendor/three-gpu-pathtracer/README.txt`): only rays that aren't still the
  camera's view through see-through surfaces skip it. On the pendant: the bulb area 120 → 220
  bright (0–255), the bulb a glowing shape behind the walls.
- **Paced by the GPU, not guessed (the owner's Mac kept losing WebGL until Safari was
  restarted):** after a page resets a Mac's GPU, Safari keeps WebGL off for it until the browser
  is quit, so a reset must not happen in the first place. The render now puts a fence after each
  piece of GPU work and sends no more until the GPU has finished it, and resizes the tiles between
  samples from how long the pieces really take (about 30 ms each, up to 16 × 16 tiles; smaller to
  start on Apple GPUs). Checked headless: pieces of 76 and 125 ms took the tiles from 2 to 4 to 9
  a side. The message when no context is given says to restart the browser.
- **The GPU reset under the render (the owner's Mac: "Can't render here: null is not an object
  (evaluating 'gl.getShaderPrecisionFormat(...)')"):** after a GPU reset Safari hands out a lost
  WebGL context, and three.js failed inside. The app also kept that failed start, so the Render
  view stayed broken until a reload. Now: the context is checked first (a clear message), a failed
  start is retried on a fresh canvas at the next Prepare, a context lost mid-render resets the
  view ("The graphics card was reset: Prepare again"), and each GPU dispatch is smaller on Apple
  GPUs (2.5 M pixel-bounces, not 5) and counts the see-through bounces (32 since today), so a Mac
  is reset less often. Checked by losing the context on purpose (WEBGL_lose_context, a null
  getContext) in headless Chromium.
- **Through more walls:** the path tracer's limit for passing through see-through plastic went
  from 10 to 32 (bounces don't count it). The owner's Thread pendant (5 % solid, wall, wings and
  rings round the bulb) lost light at 10: the bulb behind them dim. Measured: 10 to 32, the shade
  10 % and its middle 14 % brighter; 64, nothing more; about 9 % slower.
- **Light off: the bulb's light leaves the scene.** The owner's Mosso lamp (clear PC shades, 5 %
  solid, light off) rendered its shades black on a Mac, while the same file rendered clear here
  (software GPU) and a 5 % object with no socket rendered well on the Mac. The bulb's point light
  stayed in the scene at zero power when off: a division by zero in the light sampling, NaN on
  some GPUs, and a pixel with a NaN stays black. Off, it's now removed. (To confirm on the Mac.)
- **The bulb's screw cap:** the bulb now has its Edison screw (E27 3.63 mm pitch, 20 mm; E14
  2.82 mm, 15 mm), the insulator and the contact; hidden in the holder when screwed in, shown when
  the bulb comes off.

## 2026-11-24: the render taken apart; the socket's thread (claude/lampshade-light-render-wcvx6x)

- **Rendering the lamp taken apart:** the render's snapshot takes each part where the assembly
  row has it (part way or Exploded: turned and moved off its thread, as the 3D view shows it),
  and the socket, bulb and cable come out of the lamp (up along the cable past the shade round the
  bulb, or down out of a shade rising from the socket), in the 3D view and the Plan too: the
  first try left them in, and the main shade, which stays on the socket, hid the bulb. Prepared taken apart, the light goes off (the status says
  "taken apart"; the light can be turned on again); the bulb shows as opal glass. The assembly row
  now stays under the view in the Render view, and moving it lights up Prepare.
- **The socket's thread:** the holder's body has the thread the shade screws onto at the recipe's
  pitch (E27 2.5 mm, E14 2 mm, custom `thread_pitch` or `socket_pitch`): a helical surface,
  right-handed, crests at the body's diameter, roots about half a pitch in, fading in and out over
  a turn; in the 3D view, the render and the Plan's section (its teeth).
- Tests: the thread (`scripts/fixture.test.mjs`); a taken-apart scene in `render-test` (a tube on
  the Lamp's end, Exploded: "taken apart", the light off).

## 2026-11-22 (night): denoise on request, layer lines kept; the socket's shadow (claude/lampshade-light-render-wcvx6x)

- **Denoise is a button**, off until pressed (beside PNG, on a finished or stopped picture);
  **Denoise by itself** in Quality runs it on every finished one; **Denoise strength** blends the
  picture as rendered back in, at once, without rendering again.
- **Layer lines kept:** the denoiser now uses Intel's network for *clean* guides
  (`rt_hdr_calb_cnrm`): the albedo and normals here are drawn, not path traced, and told so, the
  network keeps what the normals show (the beads' round faces). The network for noisy guides had
  smoothed the lines away with the grain. Measured on a frosted lamp at 640 px, 24 samples: the
  brightness changes about 4× (3.8–4.5) more from row to row than from column to column once denoised (the
  lines), 1.1 through the grain.
- **The socket's shadow:** checked with a render: hung up (a bowl over the socket, the bulb under
  it), no room light, the inside of the bowl stays dark: the socket blocks the bulb. The render
  showed faint rings of light inside the bowl, though: the faces between turns were see-through
  in a solid part too, and light slipped through the seams where one turn's bead meets the next.
  In a solid part they're solid now.
- `render-test`: denoising pressed (not by itself), the socket's shadow, the layer lines.

## 2026-11-22 (evening): the render's denoiser; the room as a cutaway (claude/lampshade-light-render-wcvx6x)

- **Denoiser:** Intel Open Image Denoise (oidn-web 0.5.0 on WebGPU, the `rt_hdr_alb_nrm` weights
  from `oidn-weights` 2.3.0-1) runs when a preview or render is done or stopped: the float picture
  with albedo and normal guides drawn from the camera, the alpha too where a shade is see-through.
  On the test scenes at 16 samples, the noise (a pixel's mean difference from its neighbours)
  drops from 14–18 to under 1. **Denoised** beside PNG compares it with the picture as rendered;
  **Denoise** in Quality turns it off. Without WebGPU: the path tracer's edge-aware smoothing.
- **Bug: the lamp hidden with wall, floor and ceiling on:** the surfaces were solid from both
  sides, so a camera above the ceiling (or below the floor, behind the wall) saw only them, while
  the draft (front faces only) showed the lamp. Now each is solid from the room's side only: a
  cutaway. `render-test` has the scene (all three on, from above) and checks the lamp shows.
- `render-test` runs WebGPU (software) too, and checks every scene is denoised and less noisy.
- Found on the way: the path tracer now and then leaves a negative value (a silk's metallic
  coat); the display clips it, but the denoiser's transfer curve made it NaN and the whole
  picture black. The input is clamped to 0–65504 (the denoiser's range), and an output with
  invalid values falls back to the smoothing, saying why. `render-test` checks the denoised
  picture's brightness too (a black one has no noise at all).
- oidn-web hands back alpha 1 everywhere (a black background), its alpha pass
  too; the render keeps its own alpha and, over a see-through shade, denoises it as a grey picture
  through the same network. The denoised picture is a float texture read with nearest filtering
  (a float texture some GPUs can't filter reads as black).
- `scripts/smoke-test.cjs` expects the Lampshade's new **Pattern** group (from the patterns change
  on `main`, whose smoke test still listed the old groups).

**Open:** at 16–32 samples the denoiser softens the layer lines of see-through shades.

## 2026-11-22 (later): the render's settings in a side tab, typed or slid (claude/lampshade-light-render-wcvx6x)

The Render view's settings moved from the row under the view to a **Render** tab in the side
panel (shown while the view is): fold-outs (Light, Camera, Room, a Material per part, Quality)
built from the settings window's own rows (`settingRow`, `foldout`, now exported from
`settings.js`), so every value has a number field beside its slider and units. Under the view:
only Prepare, Preview, Render, Stop and PNG.

## 2026-11-22: the render: consistent, rendered on demand, plastics, camera and room (claude/lampshade-light-render-wcvx6x)

**Why:** the owner found the render inconsistent (the same scene looking like another material
after a reload), live rendering ran the Mac's GPU out of memory and froze the browser, and asked
for plastics, per-part materials, a camera and a room ([rendering.md](rendering.md)).

**What landed:**
- **The inconsistency, found:** three-gpu-pathtracer merges the scene into one geometry and
  numbers its materials by *mesh* (a group per mesh, into the flat list of all meshes'
  materials), keeping a material per *vertex*, and adds those groups to the geometry it keeps
  without clearing the last scene's. Each part was one mesh with two materials (its beads; the
  hidden faces between turns), so every mesh after it took its neighbour's material (the socket
  the hidden faces', the bulb the cap's, a wall the bulb's glow), and a second Prepare kept the
  first scene's assignments. Now one material per mesh (each part two meshes, the hidden faces
  with vertices of their own), and the merged geometry's groups are cleared before each scene.
  And the hidden faces were a material of index 1 between solids: NaNs in the transmission,
  blackening half the pixels behind a see-through shade (measured on the frosted-PETG scene:
  42–50 % black pixels; as a thin film, 0.3 %). Also gone: the raster stand-in while shaders
  compile or the camera moves (it drew transmission another way); the noise is stable; the
  camera is kept with the project instead of copied from the 3D view at Prepare.
- **Rendered on demand:** Prepare, then set up (a plain grey draft frames the picture), then
  **Preview** (640 px, 32 samples) or **Render** (1920 px, 512 samples), **Stop**; the same
  bounces for both (12). Sizes are the picture's pixels whatever the screen; the GPU's work is cut
  into tiles by pixels × bounces; the high-performance GPU is asked for. Status: compiling,
  samples, pixels, time.
- **Plastics** (`web/js/materials.js`): PLA, PLA matte, PLA silk, PETG, PETG frosted, PC clear,
  PP, ABS/ASA, TPU, wood fill, stone fill; per part with its colour and how solid, and its own
  matte, coat, sheen, silk, depth and IOR (↺ back to the plastic's). Kept with the custom colours
  (in the file too); no Prepare needed to change them.
- **Camera:** views (Front, ¾, Side, Below, Above) with Fit, lenses 24–135 mm (a new lens keeps
  the framing), the orbit kept.
- **Room:** wall, floor and ceiling at set distances (the cable ends at the ceiling), lit by the
  lamp and in the PNG; one colour.
- The bulb is opal glass: solid in the PNG (it had gone black there: see-through glass gave it no
  alpha).
- `scripts/render-test.cjs` renders five scenes (Lampshade white PLA; frosted PETG with wall and
  floor; Lamp in amber PC from below; silk gold with the light off; Thread pendant with ceiling and
  wall) and checks Stop; `scripts/fixture.test.mjs` the plastics and settings.

**Open:** a denoiser (16–32 sample previews are grainy), the room's light as a layer over a
transparent background, the picture's own shape, your own environment (HDRI).

## 2026-11-21: the 3D view comes back after the phone takes its GPU away (general-manager)

**Why:** on the owner's phone the lamps no longer showed in the 3D view (shape, toolpath, both)
while the Plan, drawn as SVG, showed everything. Not reproducible in desktop Chromium or WebKit
with the templates; the failure that matches is a lost WebGL context that the browser never gives
back (Safari on a phone, short of GPU memory: since 21 Nov the Render view's path tracer holds a
second, large context even when the view is closed). Forced in Chromium, the live site stays
blank exactly so.

- `viewport.js`: on `webglcontextlost`, waits about a second for the context to come back
  (three.js picks that up); when it doesn't (and the page is visible), a fresh canvas in the
  same place with a new renderer; the scene uploads again. Three in a minute: "The 3D view
  stopped: … Reload the page." `viewport.listen` keeps the app's double-tap listeners on
  whichever canvas is current.
- `app.js` / `render.js`: before the rebuild the Render view's path tracer is freed
  (`dispose()`: the BVH, the beads, the targets, its context); while the Render view is open, it
  waits until it closes. The render then has to be prepared again.
- Checked in Chromium on a phone-sized page: lost in the Plan and never given back, lost with a
  render prepared and open, a render prepared again afterwards, the message after repeated
  losses.

Open: whether this was the owner's phone's failure: if the lamps still don't show, the next
step is the phone's own console (Safari's Web Inspector).

## 2026-11-21: the Nutcracker (recipe-developer)

**Why:** the owner made a nutcracker as a Lamp project (an 80 mm threaded tube in a closed cap) and
asked for its own template: only the cap and a key that screws in, the tube flattening above the
cap into a large key's handle.

- `nutcracker.easycad`: two prints (cap, key) from one set of settings, general steps only (the
  salt shaker's way: sections lofted, `contour`, `spiralize`, a ring-fill bottom). The key's tube
  flattens over its own length (S-curve or straight) into a stadium handle, as long round as the
  tube by default, two lines thick (solid) by default. Checks: a key too short for the cap, a
  flattening leaning past 60°.
- In the template list (and the offline cache), tests in `nutcracker_tests.rs`, doc
  [nutcracker.md](nutcracker.md).

Open: a test print.

## 2026-11-21 (later): the Plan's fittings can be hidden (claude/lampshade-light-render-wcvx6x)

A bulb button under the Plan's zoom buttons hides the socket, bulb and cable there and shows
them again (remembered on the device; the plan's PNG follows it). `scripts/render-test.cjs`
checks it.

## 2026-11-21: the Render view: the lamp's light, path traced; socket, bulb and cable (claude/lampshade-light-render-wcvx6x)

**Why:** the owner wants to see how a bulb's light works with the shades (bouncing off solid
ones, through see-through ones, bent by the layer lines), with the light on and off, as PNGs
to put on environments afterwards ([rendering.md](rendering.md)).

**What landed:**
- **The fittings** (`web/js/fixture.js`, `fixture-mesh.js`): for every recipe with a `socket`
  setting, a standard holder (E27 40 × 55 mm, E14 28 × 45 mm, custom from the recipe), a frosted
  bulb (A60 pear on E27, P45 round on E14) and a 6 mm cable straight up, in the 3D view and the
  Plan. Placed on the part whose beads run round the holder; the socket always points down, its
  face at that section's lower end as the lamp hangs. **Hangs ↓ / ↑** turns the project over
  (kept with the custom colours, in the file too; the recipe untouched).
- **The Render view** (`web/js/render.js`, a fifth button by Plan): **Prepare** takes a snapshot
  (toolpaths swept into solid beads, the fittings, the custom colours, the hidden parts) and
  builds the BVH, once; it lights up when the project has changed since. Then it path traces
  (three-gpu-pathtracer 0.0.27 with three-mesh-bvh 0.9.18, MIT, vendored, loaded only when the
  view opens): light on (a point light in the bulb, lumens and kelvin, the glass glowing, a little
  room light) or off (sky and floor light only); each part's custom colour and solidity as its
  material (solid bounces, see-through transmits that much and refracts through the beads);
  matte, exposure, samples, bounces, resolution. Its **PNG** has a transparent background.
- **One solid wall:** the faces where a turn sits on the next (`web/js/wall.js`) are rendered
  as inside the plastic (the same refractive index both sides), so light crosses the wall once in,
  once out, bending at the beads' round faces. With every bead its own tube, a see-through white
  shade came out dark brown even at 256 samples (light trapped in each turn).
- **The 3D view's PNG** leaves the bed grid out.
- `beadGeometry` moved out of `createViewport` (exported, shared with the render).
- Tests: `scripts/fixture.test.mjs` (sizes, placement, hanging, outlines, settings read back; in
  CI); `scripts/render-test.cjs` (the views and a render in headless Chromium, light on and off,
  the PNG's alpha; not in CI: on a software GPU a 16-sample render of the Lamp takes minutes).

**Open:** a denoiser, the user's own environment (HDRI) for the light off, the light on a wall or
ceiling as its own layer, the BVH built in a worker (preparing blocks the page), the 3D view
shown hanging too.

## 2026-11-20 (evening): the robot arm: nozzle tilt in the toolpath and a KUKA program (claude/amazing-newton-9qraf8)

**Why:** the owner wants the Sphere (the Thread pendant) printed on the KUKA KR50 of the SPHR
handover (`SPHR_Full_Print_Handover-2/`), with the nozzle along the wall instead of
compensating overhangs for a Cartesian printer.

**What landed:**
- **The nozzle's direction in the toolpath** (`Toolpath::axis`), and the step
  `tilt(path, max, smooth, bed, bead)` (`tilt.rs`): up the wall from the bead underneath,
  averaged over `smooth` mm, at most `max`, growing from upright on the bed; each move's bead
  becomes its gap along the nozzle (layer height ÷ cos lean × cos(lean − tilt)), so the
  compensated wall gets its full bead back. The view's nozzle shows it; stats give the most tilt.
- `wall::up_the_wall` finds the bead underneath on a hand-built line with neither turns nor
  layers (`thread_shade`'s) too: the nearest earlier extruding move a quarter to three layers
  lower within two widths across. Before, such a line was all upright.
- **The KUKA program** (`krl.rs`): the handover's start, purge, spline settings, triggers and end;
  poses in the base frame with the handover's roll; speed per move (flow ÷ bead, at most 25 mm/s,
  wrist at most 30 °/s); screw command per mm³/s; points left out within 0.2 mm; SPLINE blocks of
  1000; a test print's stop height. Refuses travels, machine events, a nozzle past 60°, points
  off the bed. A ZIP of `.SRC` and `.DAT` from the Print tab (printer **KUKA KR50**).
- **A hand-checked fixture** (`fixtures/hand-checked/robot-square.src`, worked out in
  `scripts/hand-checked-fixtures.py`), and the owner's Sphere on the robot as a test recipe
  (`fixtures/recipes/sphere-robot.easycad`): its first 40 mm make 1,621 spline segments, about
  an hour at 60 mm³/s.
- The Thread pendant template's **Robot** group (off by default: nothing changes for the G1).
- **`scripts/robot-check.py`:** replays a program on the handover's robot model (its
  `kinematics.py`, `proxy_collision.py`, CAD proxies and fan housings): joint limits and reach,
  tool/arm/pedestal collisions, 10 mm bed clearance, and the tool against the material already
  printed (the program's own bead). Its first run showed the nozzle fans 7 mm off the bed in the
  Sphere's 40 mm test (full tilt at 45 mm up was too soon): the tilt now reaches 45° at 60 mm
  (fans 25 mm off the bed); the test then passes every check.
- **`scripts/robot-viewer.py`:** the program animated in the handover's own viewer (its
  `viewer_template.html`), from the same kind of replay.
- **The whole Sphere** showed the wrist (A5) up to 5.7° past its limit in 1,249 poses, in the
  closing top where the nozzle leans in (the 40 mm test never got there). Now the writer works
  every pose out on the handover's kinematics (`kuka.rs`, ported and tested against
  `kinematics.py`), **rolls the tool about the nozzle** where a joint would come within 10° of
  its limit (smooth, at most 1.5 °/mm), and **eases the tilt back** where even that isn't enough
  (the handover's "local tilt relief"); it refuses a program with any joint closer than 3°. The
  Sphere: 9,483 points rolled (up to 90°), 4,968 with the tilt eased (4 % of the line), every
  joint at least 3° inside, confirmed by the handover's Python; 49,641 spline segments, 14.9 h at
  60 mm³/s. A4 is counted continuously (it reached −192° once rolled, which the wrapped angle hid).

**Open:** run it on the controller (it must compile: `C_SPL`, 1000 segments a block); the
checks in the engine (they're a script for now); calibrate the screw; travels and machine events on the
robot ([roadmap.md](roadmap.md), Open).





## 2026-11-20 (evening): Thread pendant: no lip above the grip, a rounded corner at the wall (recipe-developer)

**Why:** the owner's half sphere, after #55: a lip at the top floating over the arm under it,
and the arm leaving the outer wall in a sharp corner, almost straight down.

**What landed** (`pendant.rs`):
- A bug: each point followed the shade's profile at its own height, so an arm far below the
  wall's heights (the wings compensated on their own) took the sphere's radius further down,
  wider: pushed out against the wall, it dropped up to 60° there, and the crease above the grip,
  sitting where the arm should have been, floated 9.5 mm over it. Now by the wall's height.
- The arm leaves the wall level and curves into its climb over its outer 30 % (`bridge`, a
  parabola): no corner; the rest about 18 % steeper (Sphere20test's arm 15.8° at most, was 14°).
- Test: `the_arm_leaves_the_wall_level_and_the_crease_sits_on_it` (the half sphere; it fails on
  the old code).

**Open:** a test print.


## 2026-11-20 (later): Thread pendant: the wall and the wings compensated each at its own rate (recipe-developer)

**Why:** the owner's sketch and Sphere20test: since #54 the whole layer took the wings' rate, so
the sphere's wall was squeezed flat at the equator where it stands upright. They want the wall at
its rate, the wings at theirs, the arms (the bridges) changing angle between them.

**What landed** (`pendant.rs`):
- The wall rises its own compensated layer, the wings theirs (radial lean); their heights part
  and the arm takes up the difference (its own part of the lead fading from each layer's middle
  ring, the thread's from the socket's). Scaled back only if the wings couldn't finish the grip.
- The arm's blend is now a straight line (no steeper anywhere than on average): on the owner's
  sphere the leaf's arm 14° at most instead of 23°.
- With a crease, the lead left above the grip closes faster, as fast as leaves each crease layer
  75 % of its height (from the crease's share of the arm).
- A new check: the arm's layers over 1.5 times their height (info 23), where the wings move in
  far below the wall's heights (a straight arm whose low end moves in sits high on the one below).
- `thread_shade` refuses gaps (and the crease) over 1000 mm: a fuzzed 4 × 10⁹ mm wall gap ran
  out of memory. Tested.
- Measured, the owner's files: Sphere20test 147 layers, the wall a whole layer at the equator;
  the arm over 15° on the 70° sketcher wings and the half sphere (they warn), its tallest beads
  2.7–4.4 mm where the wings move in fast.

**Open:** whether to limit how far the wings may part from the wall (trading their own
compensation for a gentler arm), and a test print.


## 2026-11-20: Thread pendant: the leaf's pocket closes with the inner ring (recipe-developer)

**Why:** the owner's half sphere: closing the gap before the socket, the middle ring (joined to
the arm) swung in onto the inner ring, a harsh overhang where the layer height, the width and the
thread are all changing.

**What landed:** with the leaf the middle ring keeps to a straight line from the wall to its
place on the socket, the inner ring the gap inside it; the gap opens and closes by the inner
ring moving. On the half sphere the middle ring's steps stay 3.1–3.5 mm while the inner ring
slows to 1.1–2.6 mm (it was 5.6 for the middle one). The sketcher's wings unchanged. Tested.

## 2026-11-20: a bigger 3D view on the phone (claude/eager-maxwell-ph399i, the general manager's files with the owner's leave)

**Why:** the owner: on the phone the 3D view was a strip; they want it about half the screen,
pinned, the settings scrolling under it.

**What landed** (`web/styles.css`, phones up to 700 px wide): the view itself 38 % of the
screen's height (at least 180 px); its controls tighter (smaller buttons, the colour sliders side
by side in one row); a smaller header. On an iPhone-sized screen (664 px seen) the view went from
92 px to 252 px, its controls from 205 px to 130 px; the settings scroll in the remaining 209 px
under the pinned view and tabs. Desktop unchanged. Smoke and agent tests pass; checked with the
owner's half sphere.


## 2026-11-19 (night): Thread pendant: the wings compensated for their radial lean, even along the leaf (recipe-developer)

**Why:** the owner: on the sphere the leaf (one straight thing) had different layer heights
along it, and the lean to compensate is the wings coming in towards the socket, not the leaf's
tips growing. And in their straight file compensation seemed to change nothing.

**What landed:**
- The wings' lean is radial only (the rings coming in or going out).
- Where the wings run, the wall and the wings both rise the thinner of the two (each at least as
  compensated as it needs), eased in and out at 0.04 mm per mm: the leaf's layers even (tested),
  no drift between the wings' heights and the wall's, so no arm climb for it. This replaces the
  balanced stretches and the 7° drift of the evening; the lead is the thread's alone again.
- The gap under each point averages this layer's rise and the one below's (a ring on the socket
  came out 2.525 mm where neighbouring layers differ).
- Info: item 21 is the thinnest gap in mm again (old recipes compare it with half a wall layer);
  the share of its layer is item 22, which the template checks.
- The owner's straight file: 171 layers with compensation, 165 without (it changes now; if the
  app showed no change it was the version before #53).


## 2026-11-19 (late): Thread pendant: the wings compensated on their own, and the leaf (recipe-developer)

**Why:** the owner's sphere: the wings and the outer shape lean differently, so each needs its
own compensation, the arm taking up the difference ("if we need more layers on the inside they
have to come from more layers from the outside"). And: no shaping the wings with the max
overhang; a graph for the leaf's silhouette (against height), the path from where the wings
start to the socket.

**What landed** (`pendant.rs`, the template):
- **The wings' own compensation:** each layer's rise for the wings from their lean (the rings
  coming in, or the leaf's edges, whichever is steeper); the wall's from the shape's. Over each
  stretch of wings both get the same number of layers: whichever needs fewer gets thinner ones
  (on a sphere the wall gives the wings layers: 187 instead of 131). In between their heights
  part only as far as the arm can climb at 7°, back to none by the socket. The lead is now two
  parts: the wings' own (fading along the arm from each layer's middle ring) and the thread's
  (from the middle ring on the socket, as before), so the thread stays a true helix (tested).
  The wings and the arm are extruded for the gap they're in; the thin-layer check is now
  relative to each layer (under half warns).
- **Wing shape: leaf** (default) or **sketcher** (sketcher files open so). The leaf: the wing
  curve is its width against height along the zone, exactly; a straight path from the wall where
  the zone starts to the socket; no max overhang (the half-a-line check stays, by eye). The max
  overhang, path and path height show only for the sketcher's.
- Measured: the owner's sphere (leaf) ±9 mm, 10°, nothing under 69 % of its layer; the Angled
  cone with a 3.2 × 1.5 mm wall now warns of a 16° arm (the thread far ahead and the 70° wings).

**Open:** a test print of a leaf sphere; adding or removing leaf points on the graph itself.

## 2026-11-19 (later): Thread pendant: wing gaps that open from none and close on the socket; the bead changes along the arm (recipe-developer)

**Why:** the owner's photo: the first turn at each wing tip hung a whole line off the slot
under it (with a 5 mm gap it was 10 mm across). They want the gap to open from none, as fast as
it can, and none on the socket ("closed pockets"). And, from their view of line widths: the
change from the wall's bead to the thread's should happen along the straight arm only, every
ring in the grip at the thread's bead.

**What landed:**
- **The wing gap** opens from none: the first turn is a line across (half a line overhang). It
  grows by what's left of half a line after the inner ring's own move each layer, and (pockets,
  `thread_shade`'s `pockets`, on by default) closes again before the grip, as fast as the max
  overhang allows on top of the inner ring's move, planned so it only opens as far as it can
  close in time. The wing-step check now counts the middle ring too. Tested.
- **The bead and the thread's height change along the arm only**: from the middle ring on the
  socket (both rings and their turns at 5 × 2.5 mm in the grip; before, the middle ring was
  4.95 × 2.47) out to the wall. On the owner's straight shade the arm climbs 19° at most (17°
  before).
- **A curve's own bead is checked** as a toolpath's width and layer are (0.05–20 mm,
  0.02–10 mm): a fuzzed 100 m wall line hung the checks after it; now `toolpath` says which
  point. And `thread_shade` refuses a line over 20 mm.


## 2026-11-19: list settings: rows in between, and a graph to drag the points on (claude/eager-maxwell-ph399i, the general manager's files with the owner's leave)

**Why:** the owner: adding a row only at the end and shifting the values down is slow; they
want rows put in between, and the points of a curve dragged on a graph, like Grasshopper's Graph
Mapper, without recomputing while dragging.

**What landed** (`web/js/settings.js`, new `web/js/curve-editor.js`):
- **A "+" on every row but the last** puts a row under it, halfway to the next, value by value
  (as many values as both have, so a corner flag isn't copied). "+ Add a row" still copies the
  last row at the end.
- **Table | Graph** above any list of points ([x, y] or [x, y, corner]); the choice is
  remembered per setting on the device. The graph draws the points on a monotone cubic through
  them (as the Thread pendant reads its curves; a corner splits it), axes 0..1 when the values
  are, else their span. A point drags between its neighbours along x and inside the axes, rounded
  to a thousandth of the axis; nothing is computed while it moves, letting go is one change
  (written into the recipe as typing is). Both views edit the same rows.
- Tested: the in-between row and the graph's helpers (`scripts/settings.test.mjs`), the smoke
  test puts a row in between and removes it; checked in Chromium (desktop, phone): a drag leaves
  the shade alone until let go, then the recipe has the new point.

**Open:** adding or removing points on the graph itself. The request test (not in CI) fails
waiting for "Send to be built", with or without this change.

## 2026-11-19: Thread pendant: layers rise a layer a turn again, no seam (recipe-developer)

**Why:** the owner's print: flat layers (the default since 17 Nov) step up to the next layer
over the last two line widths at one place, a seam straight up the whole wall, far too visible.
They want every layer rising a layer a turn.

**What landed:** "angle" layers (every point at its angle's height, as the sketcher) are the
default again: in the template, in `thread_shade` without `z_by`, and for sketcher files. The
wall rises steadily all the way round and never steps (tested: nowhere faster than a layer a
turn, a whole turn exactly its layer, with compensation and a thinner wall); the thread on the
socket is the same true helix as before, rising a pitch a turn while the wall rises its own
layer, the wings climbing between them. "flat" stays as a choice. A project saved with
"flat" keeps it: set Layers to "angle".

## 2026-11-18: Thread pendant: a thinner wall and wings than the thread (recipe-developer)

**Why:** the owner wants thin layers and lines in the shade and the wings, to save plastic, and
the socket's pitch and a thick bead only on the thread. (Done with the owner's leave in the
general manager's files too: a curve that carries its own bead.)

**What landed:**
- **Curves can carry a bead** (`Curve::bead`: a width and layer height per point), and
  `toolpath` prints each move for it (the per-move width and height the toolpath already had,
  as `bead` sets them). Moves and turns keep it; a tween or anything that remakes the points
  drops it. Tested.
- **`thread_shade`: `wall_line`, `wall_layer`** (0: the thread's). The wall and wings print
  with their own bead; the thread grows into the pitch and its own width over the layers before
  the grip (a tenth of a pitch a layer), a true helix on the socket, and back after. The line
  carries each point's bead, the first layer's for the gap over the bed (the template's `bead`
  step is gone).
- **The lead is shared**: the thread starts half of it below the wall and ends half above (all
  below with full wings), so the bridge climbs half as far. This changes yesterday's compensation
  too (the thread started level with the wall's top then): the owner's cone now runs ±3.3 mm.
- **Widths follow heights across the bridge**, so the middle ring next to the thread is as wide
  as its pitch-tall layers. The wing rings' sideways step is limited by their own rise.
- **Two checks:** the bridge climbing steeper than 15°, and the wing rings' layers thinner than
  half the wall's (new info items 20 and 21).
- **Too big is said at once:** a shade with millions of points used to be built before the
  error (a fuzzed 4 × 10⁹ mm radius took a minute); the outer wall's points are counted first.

The owner's Angled cone, 3.2 mm × 1.5 mm wall and wings, the E27 thread 5 × 2.5: 232 layers,
2,004 cm³ and 28 h instead of 2,980 cm³ and 41 h. The thread is ±11.6 mm from the wall, the
bridge climbs at most 12.5°, and no warning besides the 70° wings' (as before).

**Open:** a test print, and which nozzle: a 3.2 mm wall wants the 3 mm one (the width check
passes 1–2 × the nozzle).

## 2026-11-18: Thread pendant: compensation on the wall, the pitch only on the thread (recipe-developer)

**Why:** the owner's shades with more overhang: the compensation stopped a layer below the grip,
so from there to the top every whole layer (the outer wall too) rose a full pitch. Only the part
on the socket needs the pitch.

**What landed** (`pendant.rs`, `layer_plan` and `finish`; the default, no setting):
- The outer wall is compensated in every layer, bottom to top.
- The thread on the socket rises exactly a pitch a layer, a true helix as before (tested in
  flat and angle layers, and the half sphere's every point on the barrel).
- The thread sits below the wall in the grip and meets it at the top. Below the grip it rises a
  little less than the wall, then eases into the pitch over 4 layers, and back out over 4 above.
- In each layer the slot and wings blend the two heights by radius, so the line climbs gently
  from wall to socket and back. The extrusion is unchanged: solid, a whole pitch's bead.

The owner's Angled-cone file: 139 layers instead of 134, and the wall 2.13 mm all the way up.
The thread is 2.5 mm on the socket and at least 1.88 mm below it. The two are up to 6.3 mm
apart, and the bridge climbs at most 1 in 8.5.

**Open:** a test print. In `nodes.rs` (the general manager's), the `thread_shade` description
still says "below the thread".

## 2026-11-17: works offline again, every file (general-manager)

**Why:** the owner asked whether the app works without WiFi. It does (the engine runs in the
browser; only the Chat tab needs the internet), but the offline cache's list in `web/sw.js` was
written by hand and had fallen behind: the Plan's code (`js/parts.js`), the sketcher, and the
Lamp and Thread pendant templates were missing, so offline they worked only if used online first.

**What landed:** the missing files are on the list, and a test (`settings.test.mjs`) fails when a
shipped file (code, template, icon, vendored library) isn't, naming it. Checked in Chromium:
opened once online, then offline: reloads, the engine starts, the Lamp and Thread pendant open.
A new template or script must be added to `web/sw.js` (the test says which).

## 2026-11-17: Thread pendant: flat layers, and no zigzags where the rings start (recipe-developer)

**Why:** the owner's first look (photos of the toolpath): little zigzags by the wings near the
socket, and the whole layer rising when only the part on the socket should.

- **Zigzags:** the sketcher draws each slot straight in its own frame, so its ends landed
  0.2–0.4 mm outside the wall and the rings (most near the socket, the smallest radius), then the
  ring started on its own radius: 876 zigzags in the straight shade. The slots now land on the
  radii (tested: none, either way of layering). The sketcher's points are within 0.5 mm of ours.
- **Flat layers** (`z_by: "flat"`, the default; the sketcher's "angle" opens as flat): every layer
  level, only the thread a helix (the inner rings in the grip), easing in and out over 4 layers
  each side (all exactly a pitch); each layer steps up along its last two line widths at the seam.
  "angle" (all helical, the sketcher's) and "length" stay as choices. Tested: the wall is level
  away from the seam, the thread a true helix.

## 2026-11-16 (late): the Thread pendant, from the Thread Lampshade Sketcher (recipe-developer)

**Why:** a friend of the owner's built a Claude artifact, the Thread Lampshade Sketcher: wings
that run in from the wall and close into rings that thread onto the socket. The owner: make its
pendant here, printable, reading its settings files natively, E27 (E14 later); the general
manager's part allowed for this one.

- **`thread_shade`** (`crates/core/src/pendant.rs`): the sketcher's generator ported to Rust,
  pendant with the wings on the socket; the same points as the sketcher's own for its four files
  (to 0.00002 mm, the browser's floats; a test keeps samples of two). A project's own step, against
  "general steps" on purpose: it keeps the files and the shade the same.
- **Printable:** the first layer on the bed (`bead`), overhang compensation by layer height below
  the thread (never in it: the grip stays a true helix, tested), line width and flow as settings,
  the sketcher's checks as warnings plus one: wings stepping more than half a line a layer (its
  65–70° files do, at 6.9 mm a layer).
- **The template** `thread-pendant.easycad` (the sketcher's settings by name), in the template list.
- **The files:** Open or Load settings takes a sketcher `.json` (`web/js/sketcher.js`, tested
  with its files in `fixtures/sketcher/`, `node --test scripts/sketcher.test.mjs`, in CI); "Save
  for the sketcher" writes one back.
- Found by the sweep: a custom pitch rounded the first point a hair under the bed (fixed, tested).

Open: a test print; the E14 barrel; a pace for the wing rings; floor lamp, linear pendant and
screw part not made ([thread-pendant.md](thread-pendant.md)).

## 2026-11-16 (night): the wings' outline follows the % smoothly (recipe-developer)

**Why:** the owner's sphere (eight seams, a curve down to none): "always that pointy bit that
doesn't follow the curve", at every setting. It was the recipe: while a wing formed, the opening at
the seam rushed to its full width, then the tips waited there until the turns were half circles
(in that file: 5.5° for four layers), then ran on: a stall and a jog in the outline.

- Now the tips reach round in step with the % from the first layer; the opening widens with them
  up to the seam's angle, the turns form under them over about twice that (slowly at first, so the
  opening never needs more than the reach). The middle wall sits up to a tenth of a line over the
  wall for a few layers while a turn forms (the growth test allows that, full wings stay strict).
- No button needed: it's how every wing forms now. The tips' pace counts each level's forming
  over its own radius (a deeper level's was counted too fast).
- Test: the owner's sphere, every growing layer's tips within 20 % of the % (they stalled at 0).
  The fit-the-shape test skips layers under 3 % of wings and a bell's last two (lengths every two
  layers are too coarse where it flares flat).

## 2026-11-16 (evening): wings tried on every shape: a pace, room past 100 %, a choice of start (recipe-developer)

**Why:** the owner: the fade-in couldn't be found, wings past 100 % didn't work, "a few things
don't work". A scratch survey (every shape, in and out, 50–300 %, seams, gap, curve, fit, wide edge
down, lip) checked each print for beads with nothing under them and lines crossing in a layer.

- **Fade-in hidden on every shape but the tube:** its settings named `wing_bed` (tube only), and a
  setting shows only when every setting it names applies. Fixed; the bed start now applies only to
  the tube in the recipe too.
- **Wings start: fading in / full** (new): full puts the wings at their set % on the first layer.
- **Tips grow at most ½ line a layer** (`wing_grow`, new; 0: no limit): grown faster, wings on a
  cone or sphere hung in the air at their tips (up to 26 mm gaps) and their forming sides spread
  ~5 mm a layer. Now every bead in the survey has one under it, apart from the bell's and dome's
  own flat tops. Warns when the wings can't reach their peak at that pace.
- **Past 100 % inside:** levels by the room at each layer's radius (was an error on any E27 shade).
- **Fixed:** a level not started yet with its radius below zero drew a loop and a whole circle at
  the seam (cone 300 %); dividing by zero with no pace limit; a curve wide edge down starting at 0
  instead of its value; outside wings on a widening cone crowding the next layer (each point now
  follows the shade's radius at its own height); the dents warning on wings the room or pace capped.
- Tests: the pace (no bead hanging, inside and out; hanging without it), the full start, deeper
  wings on a wide cone (no crowding), 200 % inside on E27 (a warning, 100 % printed). The wing
  tests of other features run without the pace.

Open: outside 200 % with "same layer length" widens the tube from 23 to 144 mm over the fade-out
(a 60° flare; flipped, unprintable): maybe cap it. Tips on a narrowing top (sphere, in-out) still
overhang a little. Default pace (½ line) to check in a print.

## 2026-11-16 (latest): wings end on a whole layer, and grow without a kink (recipe-developer)

**Why:** the owner's cone (wings outside, four seams, a curve from 100 % at the throat down to
20 %, wide edge down) had one odd loop next to the throat, and a kink in the outline where the
wings went from growing round to growing along.

- **The loop:** each layer read its wings at its middle, which for the last one was half in
  the plain throat: 57 %, between the full wings and none. Now each layer reads them inside the
  wings' own stretch, carried on along the curve's slope past its last grid height (never up),
  so the last layer by the throat has 99.6 % and a bell's last layers still fade to ~2 %.
- **The kink:** a tip grew by its turn's angle up to a point, then by the tip's angle: two
  slopes meeting. The two now blend over half a turn either side (a quadratic), so the tip's
  angle has no corner as the % changes.
- A test with the owner's settings: the last winged layer ≥ 95 %, every winged layer 20–100 %,
  no jump over 0.12 between layers.

Open: nothing new.

## 2026-11-16 (later): Wings keep "wide edge down" in sight (recipe-developer)

**Why:** switching Wings on hid "Wide edge down": it shows while the shade isn't closed, and
Wings hid "Closed end" (a setting only shows while the settings its `when` names show too).

**What landed** (Lampshade and Lamp): the other way round: "Closed end" always shows and "Wings"
shows while the shade isn't closed (a closed end prints disc down, wings or not; closed, the shade
has no wings). Checked in the app: with Wings on, Wide edge down shows; closing the shade hides
Wings and Wide edge down.

## 2026-11-15 (evening): overhangs keep their plastic (general-manager)

**Correction:** the roadmap's overhang note suggested extruding less on squeezed turns and a floor
on the rise. The owner doesn't want either: every turn keeps the same plastic for even layer
lines, and the compensation is only how close the turns sit. The note now says so, with tests 5
and 6 (test 6: 80 %, steep 0.8, pivot 76, opening 160 mm).

## 2026-11-16: wings are a setting of every shape (recipe-developer)

**Why:** the owner wanted wings and shape set independently: any shape, wings on or off like the
brim, and the wings following the fades, a curve of their own, or the shape.

**What landed** (Lampshade and Lamp, [tube-with-wings.md](tube-with-wings.md)): the shapes are the
plain ones again (no "tube with wings", "cone with wings"…; old projects pick their shape again
and switch Wings on). "Wings" at the end of the Shade group switches on a "Wings" group: "Wings
follow" fades (the %, faded in and out; the tube can widen to keep the layer length), a curve
(`wing_curve`, rows of where along the shade 0..1 and %, a smooth curve through them; the fades
are not used), or fit the shape (as long as the widest layer). Inside/outside, seams, gap, rise,
start from the bed (the tube) as before. Tests `every_shape_can_have_wings` (9 shapes × 3 modes)
and `the_wings_can_follow_a_curve_along_the_shade`; the earlier tests on the new settings.

## 2026-11-15 (night, last): the widening follows the fade-out's curve; points per arc (recipe-developer)

**Why:** the owner's outlines: where the wings ran out, the wall flared hard right beside their
pointed tips. With the wings driving the radius, the wall barely widened while the wings shrank
slowly and then jumped out in the last stretch, as the turns flattened into dents.

**What landed** (Lampshade and Lamp): with "same layer length" the tube's radius now follows the
fade-out's curve from its own radius to the plain circle as long as a full-wings layer, and the
wings are as much as keeps each layer that long (the same table as the shapes with wings). And
every arc gets as many points as the chord tolerance needs at its own radius and sweep (one when
there's nothing to draw): the template as it ships drops from 9,100 points to 5,300, the owner's
259 % tube from 115,000 to 52,000. Test `fading_out_the_tube_can_widen_to_keep_each_layer_as_long`
now checks the wall half way out half way up a straight fade-out.

## 2026-11-15 (night, later): a widening tube no longer narrows where a level of wings ends (recipe-developer)

**Why:** the owner's tube (from the bed, 259 % outside on 6 seams, widening as the wings fade out)
narrowed in two places on the way up. Made before today's exact-length fix, it still guessed the
layer lengths, worst where a level of wings runs out; with the fix it was just over the engine's
geometry budget (115,000 points through ~20 list steps each).

**What landed:** the points are built with fewer list steps (each coordinate in one `flatten`),
so it fits; its wall widens all the way (16.5 to 87 mm). Test
`a_tube_widening_through_three_levels_of_wings_never_narrows`. With outside wings the outermost
level's walls end where the wings drop below 200 %: the outline steps in there by about two walls
(that's the wings, not the wall).

## 2026-11-15 (night): from the bed, the wings screw onto the socket (recipe-developer)

**Why:** the owner: with full wings from the bed (no straight start), the socket screws into the
wings themselves, so the innermost wall must fit the socket.

**What landed** (Lampshade): from the bed, inside wings put their innermost wall at the socket's
thread (the tube's wall two walls further out per 100 %); outside wings keep the tube's wall
there. A warning when the rise can't make that wall a thread (inside: rise along the wings at a
whole 100/200/300 %; outside: rise along the tube wall). Test
`from_the_bed_the_wings_screw_onto_the_socket` (both sides: the wall at the thread's radius, a
helix a pitch a turn from the first layers; the warnings).

## 2026-11-15 (evening): cone, bell, dome, sphere and flat sphere with wings (recipe-developer)

**Why:** the owner wanted the shades with wings too, but with the shape set first and the wings
following from it, rather than the % driving the shape.

**What landed** (Lampshade and Lamp, [tube-with-wings.md](tube-with-wings.md)): five more shapes,
"X with wings", each the shape X with wings that keep every layer as long as its widest
(at most the Wings %, faded in from the plain throat, stopping at a lip or straight end). The
same table that now works out the tube's widening works out the wings: per height, at 12 amounts
of wings, the amount that gives the widest layer's length. Tests
`a_shape_with_wings_keeps_its_layers_as_long_as_its_widest` (all five: within 3 % once faded in,
never over; the throat plain; wide edge down) and `a_shape_with_wings_is_a_shade_too` (a sphere
with wings in the Lamp, a straight end that takes a cone, no wing ports).

**Open:** the Plan's add buttons give new shades sizes by their shape's name (`web/js/parts.js`):
"cone with wings" etc. come with the component's defaults.

## 2026-11-15 (later): "same layer length" works out each layer's real length (recipe-developer)

**Why:** the owner's flared tube (8 seams outside, a 10 mm gap) bulged and necked where its wings
ran out: the tube's radius grew, shrank, grew again. The length of a layer while its turns
form was guessed (the full turns' length scaled down), far off with a gap; and with no fade-in
the first height had no wings (0 ÷ 0), its radius leaking into the next.

**What landed** (Lamp and Lampshade): a layer's exact length (partial turns and all) is worked
out every two layers up at 12 radii and the radius that keeps the longest layer's length is read
off between them, no Newton steps; "fade in over 0" is full wings at once; the widening starts
exactly where the fade-out does; the wings start on the straight start's end even when they
start wider (no hop). Test `a_flaring_winged_tube_widens_smoothly_to_the_end_of_its_wings` (the
owner's settings: the wall only widens, no bunched layers, one line).

## 2026-11-15 (later): STEP is the surface, not a thickened wall (general-manager)

**Why:** the owner works on exported shapes as surfaces; a wall thickened to the line width was
the wrong thing to hand over. STEP doesn't need a solid: a surface goes in as an open shell.

**What landed:** the Lampshade and every Lamp shade export `wall` itself (the surface through
the bead's middle) as STEP: one open shell of exact cones, cylinders and planes, no solid, the
sizes as designed (the default lampshade 150 mm across, was 156 thickened). `thicken` stays as a
step for a recipe that wants a solid. Checked with Open CASCADE 8: the default lampshade, a
closed bell in-out, the tube with wings and a Lamp shade each read as one valid shell. Tests and
the smoke test expect the surface model; docs and the AI's guide updated.

**For the recipe developer:** the tube with wings' `wall` is the plain tube, so its STEP has no
wings (on the roadmap).

## 2026-11-15: `when … and …`, a hand-built spiral's layer count (general-manager)

**Why:** the recipe developer's "Needs from the app" for the tube with wings: settings that hang
off a hidden one stay shown, and the app counted the wings (one long curve) as one layer; and a
Wings group of its own would have failed the smoke test.

**What landed:**
- `when A and B and …` on a `param` line: every condition must hold (each may have `not` and
  values), and every setting named must apply itself, as before. Parsed into `Condition.also`;
  the settings window, the engine's "no setting" warning, parts (names made the part's) and the
  STEP header's list of settings that apply all read it. Docs and the AI's guide updated.
- `toolpath(…, layers: n)`: how many layers a toolpath prints, for the count (0: one per curve).
- `join` doesn't count a print aid's layers (`aid`, a brim): the count is the object's.
- The smoke test checks the settings groups that show for the cone it opens with, so a shape's
  own group (hidden for a cone) can be added freely.

Tests: `a_when_can_join_conditions_with_and` (lang), `layer_counts_for_hand_built_spirals_and_brims`
(core), the `and` case in `settings.test.mjs`; the open-top golden test finds the last turn by
its turn number (with a brim the layer count is now one less). Golden G-code unchanged.

## 2026-11-15: a tube with wings prints wide edge down too (recipe-developer)

**Why:** the owner flipped a winged tube in the Plan (it hangs down from the socket, widening at
its end) and it still printed start first.

**What landed** (Lamp and Lampshade): "wide edge down" works for the tube with wings: the whole
tube end first from the bed (the schedule of the wings read from the other end, the first layer
rising off the bed through `bead`, a brim round its outermost wall), its straight start last;
shown in the same place in the lamp, its ports where they were. Tests
`a_tube_with_wings_can_print_wide_edge_down` (the owner's tube: on the bed at its widened end,
plain thread at the top, the same radii at every height turned over, the same span in the lamp)
and `the_tube_can_print_wide_edge_down` (Lampshade).

## 2026-11-15 (late night): a winged tube takes a thread only where it rises a pitch a turn (recipe-developer)

**Why:** the owner: shades must only be added where they can actually thread on, and that
depends on how the wings rise.

**What landed** (Lamp): two more ports on a tube with wings, "Wings, outside" and "Wings, inside",
along its full wings (between the fade-in and the fade-out). Rising along the tube wall: the
wall's free face; rising along the wings: the deepest wings' far wall, only at a whole 100 / 200 /
300 % with full turns; rising along the whole layer, or while the wings fade: no port (length 0),
so the Plan offers no add button and the settings no such mount. The straight start and end keep
theirs. Test `wings_take_a_thread_only_where_they_rise_a_pitch_a_turn`; the table is in
[tube-with-wings.md](tube-with-wings.md).

## 2026-11-15 (night): the tube with wings in the Lamp; layer height compensation only (recipe-developer)

**Why:** the owner wants to plan winged tubes in the Lamp, threaded onto and into other shades;
and uses only layer-height overhang compensation.

**What landed:** the Lamp's shade has the shape "tube with wings", with the Lampshade's wing
steps and a "Wings" group: its own straight start screws on (its start ports only that long),
the wings fade out up to a straight end (or stop there), and shades screw onto that end at its
radius, wider when it widened. Test `a_tube_with_wings_is_a_shade_too` (`lamp_tests.rs`): the
ports, plain circles in the straight end, full wings below, a cone on the widened end with no
collision. Width compensation is gone from the wings (both templates; "width" prints them at the
line width) and won't be kept up; the shades' "width" option stays for EasyGCode's golden tests.

**Open:** the Lampshade and the Lamp now share the wing steps as two copies too.

## 2026-11-15 (evening): overhang compensation where the winged tube widens (recipe-developer)

**Why:** with "same layer length" the tube widens as the wings fade out, and its wall leans out:
an overhang, which the owner wanted compensated as the shades' are.

**What landed** (Lampshade, tube with wings): the Overhangs settings apply: "layer height" brings
layers closer where the wall leans (each still a whole layer's bead). The fade, the widening and the lean are now worked out on a fine grid of heights,
and the layers are laid along it by their own rise, so the shape doesn't move and every layer
that doesn't lean is exactly a pitch; the top ends on the nearest whole layer. As it ships (no
widening) the path is unchanged to the last digit. Test `a_widening_tubes_overhang_is_compensated`.

## 2026-11-15 (later): wings that part at the seam; long tubes past 100 % (recipe-developer)

**Why:** the owner's renders: a wing started as a wide hole that the lines then grew back across
(its turns sat at the finished seam gap from the first layer), where it should start at the seam
and open smoothly; and their 533 mm tube with two seams outside failed past 100 % ("series:
count must be between 0 and 100000").

**What landed** (Lampshade): the turns now start together on the seam and move apart only as far
as the two sides need not to cross, reaching the finished seam gap by a quarter turn, so the
wall parts at a point and the gap opens (never wider than it ends up). The points are made one
short `series` per piece, in print order from the table of arcs, about 12 list steps a point
instead of 30: the template as it ships evaluates in 26 ms (was 50), and the owner's tube prints
at 150 % and 200 % (112,000–124,000 points). The wing settings have a group of their own
("Wings"), and with `when … and …` (general-manager) the settings that do nothing for a shape are
hidden: Wide edge down for the wings, the straight start and fade-in when starting from the bed,
the fade-out's settings unless there's a fade-out. `toolpath(layers:)` gives the app the real
layer count (213 for the owner's tube, not 17). Tests: the crease starts within 3° of the seam
and opens; the owner's tube past 100 %.

**Open:** the first print; "same layer length" is within 4 % (closed form).

## 2026-11-15: wings that start as a dent, outside, past 100 %, from the bed (recipe-developer)

**Why:** the owner's corrections and additions to the tube with wings: a small wing made four
tiny half circles (the whole shape scaled down), where it should only dip in at the seam and
turn back; and wings outside (a thread inside), a rise in the wings only (inside wings with a
thread inside), more than 100 %, and full wings from the bed.

**What landed** (Lampshade, [tube-with-wings.md](tube-with-wings.md)): a wing now starts as a
shallow dent whose turns grow from a few degrees to half circles before the wings run back;
`wing_side` (inside, outside); `wing_rise` "whole layer", "tube wall" (was "outer wall"), "wings"
(the innermost wings' inner wall a helix, the tube's wall level), blended in as the wings fade
in; `wings` up to 300 % (a second wing, then a third, grows on the inner wall at the seam);
`wing_bed` (full wings from the first layer, which rises off the bed through `bead`; a brim goes
round the outermost wall). The recipe is now one table of arcs per layer, seam and level, and
each piece's share of the rise comes from its arc, so it's as fast as before (about 60 ms as it
ships). Tests (`blocks_tests.rs`, `wings`): only forward moves while the dent is shallow; no two
pieces closer than a line as the wings grow, at 100 % inside and outside for 1–3 seams, and at
150–200 %; the tube wall's helix ("tube wall") and the inner wall's ("wings"); from the bed; the
errors and warning.

**Open:** as before (the first print; "Wide edge down" shows; the app's layer count).

## 2026-11-14 (late night): the Lampshade's tube with wings (recipe-developer)

**Why:** the owner's idea, from a sketch: a narrow tube's layers are too short to cool. Wings make
each layer longer without widening the tube ([tube-with-wings.md](tube-with-wings.md)).

**What landed:** a new Lampshade shape, "tube with wings": above a straight start (the thread,
printed as the tube is today), each layer turns back on itself at its seams onto a middle and an
inner wall, a line apart (or a line and a gap), the tips meeting a line apart at 100 %. Settings:
wings %, seams (1–8), gap, rise along the whole layer or the outer wall only (a thread outside),
straight start, fade in (linear or smooth), full wings for, fade out (0: none; linear or smooth),
and the diameter as they fade out (the same, or the same layer length: the tube widens). Small
wings start as a bump at the seam that grows. General steps only, printed with `toolpath` after
`vase_revolve` through `join`; no other shape's G-code changed (golden tests green). Tests in
`blocks_tests.rs` (`wings`): the start joins the straight part on the seam; one line, never
going down; the wings grow from a bump; no two pieces of a layer closer than a line (and the
tips meeting at a line) for 1–3 seams and with a gap; the outer wall on the thread's helix when it
rises alone; the widening keeps each layer within 3 % of full wings' length; the errors and the
warning. The new shape is also in `every_lampshade_shade_prints_both_ways_up`.

**Open:** the first print (watch the small bump's extra plastic at the seam); about 60 ms an
evaluation (the other shapes 4–7 ms); up to about 800 mm of wings (the geometry budget); "Wide
edge down" shows but does nothing for it; the app counts its wings as one layer. The settings
are in the Shade group for now (a Wings group of its own would change the smoke test's group
list, `scripts/smoke-test.cjs`). Not in the Lamp yet.

**Needs from the app** (for the general manager): a `when` that takes two conditions (`when
shape = "tube with wings" and wing_out`), so settings that hang off a hidden one stay hidden;
a way to give a hand-built spiral (`toolpath` of one long curve) its layer count, for the HUD.

## 2026-11-14 (night): a clear-out for working live (general-manager)

**What changed:** the roadmap no longer plans phases: it says what EasyCAD does today, the
decisions that stand, one **Open** list split by owner (app / recipes), and what's for later.
The dev log's November entries moved to `devlog-2026-11.md` (their open items are on the
roadmap now), and `CLAUDE.md`'s phase history became a short "where we are".

## 2026-11-14 (night): two agents, two branches (general-manager)

**What changed:** the owner split the work between two agents on long-lived branches:
`general-manager` (the app and its architecture: engine, language, app UI, G-code safety, build,
CI) and `recipe-developer` (templates, the owner's projects, tuning and test prints). The old
session branch is gone. Written down in `docs/working-together.md` (who owns which files, how a
recipe asks for a new step, merging `origin/main` before every task and every pull request,
conflicts, dev log entries ending with the branch), `CLAUDE.md` (collaboration workflow, read
order) and the README.
