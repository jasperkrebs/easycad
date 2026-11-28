# Mosso Lamp 300: toolpath handover for the KUKA KR 50 cell

Dated 28 November 2026. Made against the SPHR full-print handover of 20 November 2026 (same cell:
KR 50 R2500, KRC5, pellet extruder over EthernetKRL).

This package gives you **what to print**, not how the arm moves. It holds each part's bead
centreline (where the nozzle tip goes, in order, with the bead it lays) and the threads' sizes.
Your pipeline (or your agent) does what it does for the globe: chooses the nozzle's lean and
roll, solves the arm, checks the fans, bed, pedestal and material, and writes the SRC, DAT and
ZIP. The threads are tuned here, with one command (see "Tuning the threads").

## Start here

- Open `Preview.html` in a browser: both prints, coloured by the wall's lean, threads in red.
- Print the **fit test first**: `Test_threads/main.json` and `Test_threads/cone.json` (the
  threads plus 5 mm of each shade: 27 and 11 turns, 39 and 18 cm³, 33 and 16 minutes at the
  design's 20 mm³/s). Screw the main test onto an E27 lamp
  holder and the cone test onto the main test. Then tune the threads and print `Full/`.
- To use this package in Claude, ChatGPT or Codex, attach the ZIP (or this file, the two
  `Full/` or `Test_threads/` JSON files and `threads.json`) with your own SPHR handover.

Example prompt to copy

> Read HANDOVER.md from the Mosso Lamp 300 package as the part to print, and my SPHR handover as
> the cell. Build the robot program for Test_threads/main.json the way the SPHR globe is built:
> the same tool, base, bed, start, purge, finish and checks. Keep every point's x, y and z and
> the print order; choose the nozzle's lean and roll within the rules in HANDOVER.md. Tell me
> what you changed, the screw commands you used, and what the simulation verified.

## The two prints

| Part | Height | Thread (as printed) | Wall above it | Points | Volume | At 20 mm³/s |
|---|---|---|---|---|---|---|
| `main` | 183.8 mm | z 0–61.5 mm, 24.6 turns | cone to Ø120 mm opening with a woven 28-wave pattern, leaning up to 63° | 18,652 | 211.5 cm³ | 2 h 57 min |
| `cone` | 109.0 mm | z 0–21.5 mm, 8.6 turns | plain cone to Ø300 mm, leaning 60° for most of its height | 4,248 | 364.0 cm³ | 5 h 04 min |

Both print **thread down on the bed**, each as one continuous spiral (one travel to the first
point, no other travels), 2.5 mm a turn along the wall, line width 4.8 mm. Both have the shade's
lean eased in over a 25 mm fillet above the thread.

How they go together: `main`'s thread is a **double-sided thread**. Its inside screws onto the
E27 lamp holder; its outside takes the `cone`, whose thread sits from 1 to 21 mm up `main`'s
thread, both shades opening the same way.

## The threads (as built with the project's settings)

| | Nozzle centreline Ø | Bore Ø (inside face) | Outside Ø | Hand |
|---|---|---|---|---|
| `main`: on the E27 holder (inside) and holding the cone (outside) | 44.8 | 40.0 | 49.6 | right |
| `cone`: on `main` | 54.4 | 49.6 | 59.2 | right |

A face is the centreline ± half the line width. The thread itself is the bead: one bead a turn at
the 2.5 mm pitch (E27's pitch), so the bead's crest and the groove between turns are the thread's
crest and root. `threads.json` holds these numbers as built, every time you rebuild.

Compared with your globe's E27 throat (nozzle centreline Ø46.0 mm, 4.5 mm bead, 41.5 mm bore),
this one is 1.5 mm tighter on the bore at the project's settings. **To match your proven throat,
build with `fit=1.5 line=4.5`** (centreline Ø46.0, bore Ø41.5). The project's own values were
tuned on a Ginger G1 with a 4.8 mm line; which is right for your bead is what the fit test shows.

## One setting changed for the robot

`tuning.json` ships with `steady` off. The project has it on, which suits the Ginger: the first
turn keeps the full flow and runs faster where the bead is still thin (up to 128 mm/s at the
start). Off, the first turn keeps the wall's speed and its flow grows from nothing instead, as
your globe's screw ramp from command 180 does. Set it back with `--set steady=true`.

## Tuning the threads (and anything else)

The package carries the EasyCAD project (`mosso-lamp-300.easycad`) and the engine that builds it
(`engine/`, WebAssembly; no network, no AI). One command rebuilds every file with any setting
changed:

```sh
node rebuild.mjs --set fit=1.5 --set joint_fit=0.2
node rebuild.mjs --list
```

The first rebuilds with the socket fit +1.5 and the joint fit +0.2. The second lists every
setting with its range.

Your changes are added to `tuning.json`, so the next `node rebuild.mjs` builds the same. It writes
`Full/`, `Test_threads/`, `threads.json`, `Preview.html` and `project-tuned.easycad`, which is
the project with your values in it and opens in EasyCAD. It needs Node 18 or newer.

| Setting | What it moves | Scale |
|---|---|---|
| `fit` | `main`'s thread on the lamp holder (both its faces, and so the cone too) | **on the diameter**: +1 makes the bore 1 mm wider |
| `joint_fit` | the `cone`'s thread on `main` | **on the radius**: +0.1 gives 0.2 mm more clearance across the diameter |
| `line` | the line width: each thread's centreline moves so its face stays put (`main` 's bore stays at E27 + `fit`; the cone stays a line out from `main`'s outside face) | mm |
| `flow`, `shade_flow` | mm³/s; the speeds follow (speed = flow ÷ bead area), the path doesn't move | |
| `cone.opening`, `main.opening`, `cone.transition`, … | the shapes | mm |

A tighter thread is a negative fit. Change one thing at a time, print the fit test, and keep
the values that screw well in `tuning.json`.

## What your side chooses, and what it must keep

You choose:
- **Nozzle lean and roll.** Each point carries `up_x, up_y, up_z`: up the wall there, the
  direction the bead below lies. Leaning along it as far as your cell allows (your globe's
  45° cap) is the design's intent for the shades: the walls lean 60–63°, so 45° leaves 15–18°
  for the bead to overhang. Roll is free.
- **Speed and flow, together:** scale them by the same factor (the path's `flow` column is
  mm³/s; your screw commands per mm³/s are yours). The `speed` column is the design's speed at
  20 mm³/s, 1.9 mm/s on a full 4.8 × 2.5 mm bead; your cell will want more.
- Start, purge, heating, cooling, finish, approach, everything about the cell, as for the globe.

Keep:
- **Every point's x, y, z and the print order.** Don't reverse, mirror or re-slice the spiral:
  its direction is the thread's hand (both right-hand), and both parts must keep it to screw
  together.
- **The threads upright and exact.** In the thread (z 0 to 61.5 mm on `main`, 0 to 21.5 mm on
  the cone) the wall is vertical and `up` is straight up: keep the nozzle upright, the radius as
  given (no spline shortcut or point reduction that moves it by more than 0.05 mm), and 2.5 mm a
  turn. If the thread needs to change, change it here and rebuild.
- **The bead sizes.** If your bead is not 4.8 mm, rebuild with `line` set to it rather than
  scaling the extrusion.

How the shades were sliced: along the wall ("surface" slicing). Each turn steps 2.5 mm along the
wall, not 2.5 mm up, so where the wall leans 60° a turn rises about 1.25 mm. The `height`
column is that step along the wall (2.5 mm everywhere). A nozzle leaning along the wall lays each
bead straight onto the one below, which is what this was drawn for.

## Columns of the JSON files (format `easycad-beads 1`)

Each file: `format`, `project`, `part`, `frame`, `settings` (every setting as built), `stats`
(points, layers, height mm, length mm, volume mm³, time s at the design's speeds), `columns`,
and `points` (one row per point, in print order). `Test_threads/` files add `test`.

| Column | |
|---|---|
| `x`, `y`, `z` | the nozzle tip in the part's frame: the bed at z = 0, the part's axis at x = y = 0, mm |
| `up_x`, `up_y`, `up_z` | unit vector up the wall at this point (straight up in the threads, on the bed and on the first turn) |
| `width`, `height` | the bead of the move that ends here: line width and step along the wall, mm |
| `flow` | mm³/s of that move (0 for the travel) |
| `speed` | mm/s of that move at the design's flow (0 for the travel) |
| `travel` | 1 for the travel to the first point, else 0 |
| `layer` | the toolpath's layer from 1; a vase-mode spiral like these has two, its first turn and the rest, so use `turn` |
| `turn` | position along the spiral in turns (the turn number is its whole part + 1) |

Place each part with its axis on your print centre and its z 0 on your bed's first-layer height,
as you do the globe. The first point is a travel to the bed at z 0; the first turn then rises
from the bed into the spiral, its flow growing from nothing to the full bead at a steady speed
(see "One setting changed for the robot").

## What was checked here, and what wasn't

Checked here: the toolpaths come from the project without errors or warnings. Each file's
length, volume and time add up from its own rows to the engine's figures. The threads'
diameters, hand and heights are measured from the files themselves (`threads.json`), and both
are right-hand. With `fit=1.5 line=4.5` the main thread matches your globe's E27 throat.

Not checked here: anything about the arm (reach, joints, fans, bed and material clearance), the
extrusion at your screw commands, cooling on the 60° shades, or whether the threads screw
together at these fits. That's the fit test and your simulation.

## Files

| File | |
|---|---|
| `HANDOVER.md` | this file |
| `Preview.html` | both parts, turnable, coloured by the wall's lean; the threads' table |
| `Full/main.json`, `Full/cone.json` | the two prints' bead centrelines |
| `Test_threads/main.json`, `Test_threads/cone.json` | the fit test: the threads and 5 mm of shade |
| `threads.json` | the threads' diameters, heights and hand, as built |
| `mosso-lamp-300.easycad` | the EasyCAD project as designed (its printer line is the Ginger G1 it was tuned on) |
| `tuning.json` | the settings changed from the project (as shipped: `steady` off) |
| `project-tuned.easycad` | the project with `tuning.json` written in |
| `rebuild.mjs`, `engine/` | rebuilds all of the above |
| `MANIFEST.sha256` | checksums |
