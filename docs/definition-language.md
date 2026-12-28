# The EasyCAD definition language (v0.1)

*Status: **v0.1 is implemented** (Phase 1a, 15 Oct 2026): the parser is `crates/lang`, the
evaluator and nodes are `crates/core`. Phase 1b (15 Oct 2026) added fields (numbers that vary
over space), general toolpath steps, and files: G-code and STL (§2.1). Phase 1c added the
Grasshopper-style toolbox: points and planes, the coordinate fields `x`, `y`, `z`, 3D transforms
that take fields (a different move, turn or scale for every point), curve and list tools,
surfaces from curves, and `spiralize` (vase mode through any layers, tilted ones included). §2
says exactly which syntax works today and what comes later; §6 lists the steps you can use, with
their Grasshopper names. The format was approved
on 14 Oct 2026; syntax and node names may still change, and every file starts with its version
so old files can be migrated.*

> **In plain words:** this is the *project file*. It has nothing to do with the chat commands
> like `height 200`. When you save a project, this is what gets written:
> - your settings (the values in the settings window);
> - the recipe (the steps that turn them into a shape, curves, a toolpath and G-code);
> - optionally, presets and your conversation with the agent.
>
> When you open it again, EasyCAD rebuilds the same window, shape and toolpath. You never have
> to read or write this text yourself; the app and the agent do. It's simply there if you want
> to look.

An EasyCAD document (`*.easycad`) is a **Grasshopper definition written as text**:

- **parameters** at the top become sliders, toggles, dropdowns and draggable handles;
- every **named line** below is one node;
- every **name you reference** is a wire.

The same file is what you edit with sliders, what the Recipe tab shows, and what the agent
writes.

Why a small language and not JSON, Python or JavaScript (details in
[research.md](research.md#35-research-on-ai--cad-2026)):

- **LLMs write compact functional CAD code most reliably.** OpenSCAD-style code beats CadQuery
  and JSON in the 2026 benchmarks.
- **Dataflow-only text maps 1:1 onto a node graph**, the way Dynamo's DesignScript does.
  Imperative code with loops doesn't.
- **It's safe.** There are no loops, no mutation and no file or network access, so a
  definition written by an AI can't do anything except compute geometry.

---

## 1. Five examples

### 1.1 Twisted star vase (sliders + list replication)

This is the app's first template (`web/templates/twisted-vase.easycad`), exactly as it ships:

```
easycad 0.1
project "Twisted star vase"
printer "Bambu P1P 0.4"
note "A rounded star that shrinks and twists as it rises, printed as one continuous spiral (vase mode)."

group "Shape"
param height    = 160 mm  in 40..300          "Height"
param radius    = 45 mm   in 10..150          "Tip radius"
param points    = 7       in 3..16 step 1     "Star points"
param depth     = 18 %    in 0..60            "Star depth"
param twist     = 90 deg  in -360..360        "Twist"
param top_scale = 0.8     in 0.3..2           "Top scale"

group "Print"
param layer     = 0.3 mm  in 0.08..3          "Layer height"
param line      = 0.6 mm  in 0.2..10          "Line width"
param speed     = 40      in 2..300           "Speed (mm/s)"

# One rounded star, copied every few degrees of twist: each copy scaled, turned and lifted.
outline  = star(points, outer: radius, inner: radius * (1 - depth)) |> smooth
t        = range(0, 1, count: 16 + abs(twist) / 3)
sections = outline
           |> scale(lerp(1, top_scale, t))
           |> rotate(twist * t)
           |> move(z: height * t)
wall     = loft(sections)
vase     = cap(wall)
path     = vase_spiral(wall, layer: layer, width: line, speed: speed)

show vase
print path
```

What you get in the app:
- a settings window with two groups (Shape, Print);
- six steps, each listed in the Recipe tab with what it made (`list of 46 curves`, …);
- a solid to look at and a toolpath to print, with its print estimate.

`t` is a list of numbers, so `scale`, `rotate` and `move` each run once per number and
`sections` is a list of 46 curves. Asking for "less twist at the bottom" changes one line
(`rotate(twist * t^2)`). Making it taller is a slider.

### 1.2 Attractor panel (the classic Grasshopper demo)

*Later: needs nodes from later phases (`rectangle`, `extrude`, `grid_points`, `difference`, …).*

```
easycad 0.1
# Perforated panel: hole size grows with distance from an attractor point

param width     = 200 mm in 50..400  "Panel width"
param height    = 120 mm in 50..300  "Panel height"
param thickness = 3 mm   in 1..10    "Thickness"
param cols      = 14     in 2..40    "Columns"
param rows      = 8      in 2..30    "Rows"
param attractor = point(60, 40)      "Attractor"        # shown as a draggable dot
param r_min     = 1.5 mm in 0.5..10  "Smallest hole"
param r_max     = 6 mm   in 1..20    "Largest hole"

panel  = rectangle(width, height) |> extrude(thickness)
grid   = grid_points(width, height, cols: cols, rows: rows, margin: r_max + 2 mm)
d      = distance(grid, attractor)                       # one distance per grid point
r      = remap(d, to: r_min..r_max)                      # one radius per grid point
holes  = circle(center: grid, r: r)                      # one circle per grid point
         |> extrude(thickness + 2 mm)
         |> move(z: -1 mm)
result = difference(panel, holes)                        # subtract the whole list

show result
export result as "panel.3mf"
```

No loops anywhere: `grid` is a list, so `distance`, `remap`, `circle` and `extrude` all run
once per item (Grasshopper's list matching). Dragging the attractor dot in the viewport
updates the parameter and re-evaluates, with no AI involved.

### 1.3 Box with lid (fit tolerances, the "SolidWorks" side)

*Later: needs solids (`rounded_rect`, `extrude`, `offset`, booleans).*

```
easycad 0.1
# Box with a press-fit lid

group "Box"
param inner_w   = 80 mm   in 20..250  "Inner width"
param inner_d   = 50 mm   in 20..250  "Inner depth"
param inner_h   = 40 mm   in 10..200  "Inner height"
param wall      = 2 mm    in 0.8..5   "Wall"
param corner    = 6 mm    in 0..20    "Corner radius"

group "Lid"
param lid_h     = 8 mm    in 3..30    "Lid height"
param lip       = 6 mm    in 2..15    "Lip depth"
param clearance = 0.25 mm in 0..1     "Lid clearance"   @assumed

outline = rounded_rect(inner_w + 2 * wall, inner_d + 2 * wall, r: corner)
body    = outline |> extrude(inner_h + wall)
cavity  = outline |> offset(-wall) |> extrude(inner_h) |> move(z: wall)
box     = difference(body, cavity)

top     = outline |> extrude(wall)
ring    = outline |> offset(-wall - clearance) |> extrude(lip)
hollow  = outline |> offset(-2 * wall - clearance) |> extrude(lip)
lid     = union(top, difference(ring, hollow) |> move(z: wall))
          |> move(x: inner_w + 2 * wall + 10 mm)          # print it next to the box, lip up

show box, lid
export [box, lid] as "box-with-lid.3mf"
```

`@assumed` tells you the agent guessed the clearance. The Params panel shows it with a badge
until you confirm it.

### 1.4 A texture made by the toolpath (EasyGCode heritage)

The second template (`web/templates/ribbed-cylinder.easycad`): the shape is a plain cylinder,
and the ribs exist only in the toolpath.

```
easycad 0.1
project "Ribbed cylinder"
printer "Bambu P1P 0.4"

group "Shape"
param radius = 40 mm   in 15..120              "Radius"
param height = 100 mm  in 20..250              "Height"
param ribs   = 12      in 3..40 step 1         "Ribs per turn"
param drift  = 0.02    in -0.5..0.5 step 0.01  "Rib drift per layer"
param size   = 1.5 mm  in 0..5                 "Rib size"

group "Print"
param layer  = 0.3 mm  in 0.08..3              "Layer height"
param line   = 0.8 mm  in 0.2..10              "Line width"
param speed  = 30      in 2..300               "Speed (mm/s)"

base = circle(radius)
wall = loft([base, base |> move(z: height)])
path = vase_spiral(wall, layer: layer, width: line, speed: speed)
       |> wave(amplitude: size, count: ribs + drift)

print path
```

This is EasyGCode's model: geometry *is* the toolpath. `wave` counts in waves per turn along
the spiral, so a whole number stacks the ribs straight up, a small fraction makes them drift
round slowly, and a half (`ribs + 0.5`) makes alternate layers interlock. Extrusion comes from
the bead cross-section (`(w − h)·h + π·(h/2)²`).

### 1.5 EasyGCode's spiral disc, from general steps

The fourth template (`web/templates/spiral-disc.easycad`). In EasyGCode the spiral disc is a
dedicated generator, written into the app's code. Here it's a recipe built from general steps,
and its G-code is the same as EasyGCode's, command for command (a golden test checks it):

```
group "Disc"
param outer    = 60 mm   in 5..150          "Outer radius"
param ring     = 35 mm   in 1..150          "Ring radius"
param open     = 200 %   in 100..400        "Spacing at the ring"
param band     = 0 mm    in 0..50           "Full-spacing band"
param fade_in  = 15 mm   in 0..150          "Fade inside the ring"
param fade_out = 15 mm   in 0..150          "Fade outside the ring"
param bumps    = 21      in 1..99 step 2    "Bumps per turn"
param layers   = 1       in 1..20 step 1    "Layers"

group "Print"
param layer    = 0.6 mm  in 0.1..3          "Layer height"
param line     = 2 mm    in 0.2..6          "Line width"
param speed    = 20      in 1..100          "Speed (mm/s)"

# Turns sit one line width apart, spreading to `open` around the ring.
near    = fade(distance(circle(ring)), inside: fade_in, outside: fade_out, band: band)
spacing = line * (1 + (open - 1) * near)
odd     = 2 * floor(bumps / 2) + 1             # odd, so a bump always faces the next turn's dip
disc    = spiral(outer: outer, spacing: spacing, min_samples: 16 * odd)
wiggly  = interlock(disc, bumps: odd, width: line)
path    = toolpath(wiggly, width: line, layer: layer, speed: speed) |> stack(layers)

print path
```

`near` is a *field* (§3): a number at every point of the bed, 1 on the ring and fading to 0
away from it. Arithmetic with a field gives a field, so `spacing` is a field too, and `spiral`
spreads its turns wherever `spacing` is larger. Nothing in these steps knows about discs: the
same `fade`, `spiral`, `interlock`, `toolpath` and `stack` build other things.

### 1.6 A cylinder cut by a tilted plane (tilted layers)

The fifth template (`web/templates/cut-cylinder.easycad`). The top of a cylinder is cut at an
angle. The layers in between blend from the flat bottom to the slanted top, like Tween Curve in
Grasshopper. They are printed as one spiral, each move extruded for its own layer height:

```
base   = circle(diameter / 2)
cut    = plane([0, 0, height]) |> rotate(angle, axis: [0, 1, 0], center: [0, 0, height])
top    = base |> project_along(cut)
layers = tween(base, top, range(0, 1, count: round(height / layer) + 1))
path   = spiralize(layers, width: line, flow: flow)
```

Read it like a Grasshopper definition:
- **Circle** → `base`.
- **Plane Normal** at the height, then **Rotate 3D** about Y → `cut`.
- **Project Along** Z onto it → `top`, the slanted top edge.
- **Tween Curve** with a **Range** of factors → `layers`.

`spiralize` blends each layer into the next in one continuous spiral (vase mode). Layers are
thin on the low side and thick on the high side, and every move is extruded for its own height.
The flow (mm³/s) stays the same, so the thin side is printed faster. With the angle at 0 it is
ordinary vase mode, and through flat, evenly spaced layers `spiralize` prints exactly like
`vase_spiral` (both golden-tested against EasyGCode). Through tilted layers it is checked
against a hand-checked fixture (`fixtures/hand-checked/`).

The same toolbox does it another way too: `move(z: height + tan(angle) * x)` lifts every point
of the circle by its own amount (a *field*, §3). It lands on the same slanted top.

### 1.7 Geometry only

Not every project is printed by EasyCAD. A recipe without `print` is plain geometry: shown,
and saved with `export … as "….stl"` for a slicer or another program. The sixth template
(`web/templates/turned-vase.easycad`) turns a profile through five points around the Z axis:

```
profile = interpolate([[foot, 0, 0], [belly, 0, height * belly_at], [neck, 0, height * neck_at], [lip, 0, height]])
body    = revolve(profile)
solid   = cap(body)

show solid, profile
export solid as "turned-vase.stl"
```

`[foot, 0, 0]` is a point written as a list. Every radius and height is a setting, like number
sliders feeding Construct Point.

---

## 2. Syntax

Everything below is implemented in v0.1 unless it says *later*.

```
file      = header? statement*                  # one statement per line
header    = "easycad" VERSION
statement = project | printer | note | group | param | binding | output

project   = "project" STRING                    # name in the window title and file name
printer   = "printer" STRING                    # default printer profile
note      = "note" STRING                       # free notes, any number of lines
group     = "group" STRING                      # following params go into this group
param     = "param" NAME "=" literal UNIT? modifier*
          | "param" NAME "=" list (STRING | "@" NAME)*  # a list setting: a label, @attributes
literal   = "-"? NUMBER | STRING | "true" | "false"
list      = "[" (item ("," item)*)? "]"         # numbers, or rows of numbers
item      = "-"? NUMBER | "[" "-"? NUMBER ("," "-"? NUMBER)* "]"
modifier  = "in" NUMBER ".." NUMBER             # slider range, in the setting's own unit
          | "step" NUMBER                       # slider step; typed values snap to it
          | "of" "[" choice ("," choice)* "]"   # a dropdown
          | STRING                              # the label
          | "@" NAME                            # @assumed, @locked, @hidden, @mark
          | "when" cond ("and" cond)*            # cond: "not"? NAME ("=" literal | "=" "[" choice ("," choice)* "]")?
                                                # shown only while it applies: `when brim`
                                                # (on, not 0), `when shape = "own"`,
                                                # `when shape = ["sphere", "flat sphere"]`;
                                                # with `and`, all must hold:
                                                # `when shape = "wings" and wing_out`

binding   = NAME "=" expr                       # one node
output    = "show" NAME ("," NAME)*             # draw these steps
          | "print" expr ("with" expr)?         # a toolpath to print (and the printer); one per part
          | "export" expr "as" STRING           # a file to save: .stl, .step or .gcode (§2.1)

expr      = sum ( "|>" NAME args? )*            # a |> f(x) means f(a, x); a |> f means f(a)
sum       = product (("+" | "-") product)*
product   = unary (("*" | "/") unary)*          # no % operator: % is a unit; use mod(a, b)
unary     = "-" unary | power                   # -t^2 is -(t^2), as in maths
power     = primary ("^" unary)?                # 2^3^2 is 2^(3^2)
primary   = NUMBER UNIT? | STRING | "true" | "false" | NAME | NAME args
          | "[" (expr ("," expr)*)? "]" | "(" expr ")"
args      = "(" (arg ("," arg)*)? ")"
arg       = (NAME ":")? expr                    # positional ones first, then named ones
comment   = "#" … end of line
```

- A statement continues on the next line while brackets are open, or when the next line starts
  with `|>`.
- **Units:** `mm cm m inch` for lengths, `deg rad` for angles (`90°` works too), `%` for ratios
  (18 % is 0.18).
  The engine works in mm, degrees and plain ratios; a bare number is taken as one of those.
  Inches are written `inch` because `in` is the range keyword. A setting keeps its own unit in
  the settings window (18 %, 90°).
- **Reserved words** (they can't name a setting or a step): `easycad project printer note group
  param show export print true false in of step as with`.
- **Built-in names:** `pi` is 3.14159…, and `x`, `y`, `z` are the coordinates of each point as
  fields (§3). A setting or step with the same name wins.
- **Points** are written `point(x, y, z)` or as a list of 2 or 3 numbers, `[x, y, z]`, wherever a
  point or vector is asked for. `[[0, 0], [10, 0], [10, 10]]` is a list of points.
- **List settings** hold a list of numbers or rows of numbers:
  `param body = [[0, 33], [0.45, 38], [1, 32]] "Body radius (mm) at heights 0–1"`. The settings
  window shows a table (a row each, with buttons to add and remove rows); the steps get the
  list as it is (`sample(x, body)` is the first column of rows of two). Numbers in a list are
  in the engine's units (mm, plain ratios), so a list setting takes no unit, range or step.
- **Limits**, so a hostile file can't hang or crash the app: 256 kB per recipe, expressions
  nested at most 128 deep, lists at most 32 levels deep, at most 4 million points and list
  items per run, and 1 million points per toolpath. Going over gives an error message.
- *Later:* domains as values (`r_min..r_max`), comparisons (`== != < <= > >=`), `and`/`or`/`not`,
  `if … then … else`, record fields (`b.size`) and indexing (`list[0]`), units for speeds and
  temperatures (`mm/s`, `°C`), settings that hold geometry (`param attractor = point(60, 40)`),
  and `of printers()`.

### 2.1 Files: G-code, STL and STEP

**Speed as volumetric flow.** The toolpath steps take `flow:` in mm³/s (a setting like
`param flow = 8 in 1..25 "Flow (mm³/s)"`). Each move's speed then follows from its bead:
speed = flow ÷ bead area, and the G-code feed is flow · 60 ÷ area, rounded, exactly like
EasyGCode's flow mode (golden-tested). A thicker bead is printed slower, so the printer's
melt rate is what you set. `speed:` (mm/s) still works when you want a fixed speed. The
Print tab checks the flow against the printer's "max flow" setting.

- `print path` is what the printer prints. **G-code for the chosen printer** (Print tab) is one
  tap away. A project can print **several parts**, one `print` line each (`print base`,
  `print lid`): each gets its own G-code file (`<project>-<part>.gcode`, the part named after
  its step), estimate and checks, and they all share the project's settings and printer (the
  first `print`'s). Each part prints where the recipe puts it, usually all on the bed's centre,
  one file after the other; the 3D view has a toggle per part that shows or hides it, together
  with the shown shapes only it is made from (a `show container` belongs to `print base` when
  only `base` is made from it). It is written the way EasyGCode writes it: the same start and end blocks, `G90` with
  relative extrusion (`M83`), E from the bead model (mm³ on the pellet printer, mm of filament on
  the P1P), the part fan from the second layer, coordinates with 3 decimals and E with 5.
  Golden tests compare it with G-code written by EasyGCode itself (`fixtures/easygcode/`).
- `export shape as "shape.stl"` offers a shape (surfaces and solids, or a list of them) as an
  **STL** file, for any slicer or CAD program. `export shape as "shape.step"` (or `.stp`) offers
  it as a **STEP** file (AP214), for a manufacturer who slices it their own way, or for CAD: a
  surface of revolution is written exactly, each span of its profile a true plane, cylinder or
  cone bounded by circles, and any other shape as its mesh of flat triangles. Solids (from
  `thicken`, or `cap`) are `MANIFOLD_SOLID_BREP`s; surfaces without thickness are surface
  models. The header lists the project's settings as they apply (a thread printed by the bead,
  as the lampshade's, isn't in the shape: the socket and pitch are read there).
  `export path as "name.gcode"` offers another toolpath as G-code. Other file types are a
  warning for now (3MF and DXF come later). Inside a component, the file is named after the
  part (`main-shade.step`).
- **`thicken(surface, thickness)`** makes the printed wall: the surface offset half the
  thickness to each side, normal to it, and closed across both ends (a vase-mode wall is a bead
  a line wide centred on its path, so `thicken(wall, line)`). A surface of revolution stays
  exact; a loft is offset point by point. A bend tighter than half the thickness is refused
  rather than written folded. The result is a solid for `export` (STEP or STL), not for slicing.
  The templates export the surface itself (an open STEP shell, no thickness), which is what CAD
  programs work on; `thicken` is there for a recipe that wants the solid.
- G-code is checked before it's written: every point must be on the bed and below the build
  height (both from the printer settings), and every extrusion sane. A toolpath that fails gets
  a message instead of a file. The recipe's origin sits at the bed point set in the printer
  settings (the Ginger G1's bed centre by default; EasyGCode's 125/125 on the Bambu P1P).

### 2.2 Components and parts (several of the same thing)

A **component** is a recipe within the recipe; a **part** is one copy of it with its own
settings. The lamp builder (`docs/lamp-builder.md`) makes every shade a part:

```
param line = 6 mm in 1..12 "Line width"         # shared by every part
on_socket = [20, 0, 1, 1000, 1]

component shade "Shade"
  group "Shape"
  param shape = "cone" of ["tube", "cone", "bell"] "Shape" @ask
  param height = 100 mm in 10..400 "Height"
  input mount = on_socket "Mounted on"           # another part's port
  r = item(mount, 0)
  …
  port end_out = [r_end + line, top, -1, 20, 0] "End, outside"
  print place(path, z: z0, flip: down)
end

part main = shade()
part tube = shade(mount: main.end_out, shape: "tube", height: 300 mm)
```

- Inside a component: `param`, `group`, steps, `show`, `print`, `export`, and two statements of
  its own: `input name = expression "Label"` (a value from outside, by default the expression;
  a part's line can give another part's port instead) and `port name = expression "Label"` (a
  place other parts can be mounted). It ends with `end`. A `port` outside any component is the
  project's own (a socket), listed with no part, for parts to mount on.
- An `input` can be `@hidden` (written after its label): a value the app writes, not shown in
  the settings window (the lamp's `blend_from`, `blend_to`).
- `part name = component(setting: value, …)` makes a copy. Every name inside the component is
  the part's own, `part.name` from outside (`tube.shape`, `main.end_out`); names from outside
  the component (`line`) are shared. Settings the line doesn't give keep the component's
  values. Each part's `print` is its own G-code file, named after the part.
- In the settings window each part is a fold-out of its own; an input shows as a list of the
  ports it can be mounted on. Moving a part's slider writes the value into that part's line
  (adding it to the line when it wasn't there); `@ask` settings are a new part's choices (the
  Plan offers them on its add buttons and on the selected part's bar).
- `place(path, z, flip, x, y, tilt, turn)` puts a part where it goes in the assembly, for the
  view: it's still printed as it is, on the bed. The engine warns when placed parts' beads run into each other.
  A part the assembly takes several of is printed once and shown again: `print place(path, z: 0)`
  and `show place(path, z: 54)`; every copy counts as that part in the views.
- A port named `holder` outside any component, `[its face's height, which way its body goes from
  there (1 up, -1 down)]`, says where the lampholder is, for a lamp that rests on it.
- `mark curve for setting, setting "Label"` marks a piece of the shape for the **Plan**: drawn
  there (in the XZ plane: x from the axis, z up, as a profile is drawn), a tap on it leads to
  the settings named, the first that shows opened and all of them lit up. In a component the
  settings are the part's own. The lampshade marks its throat, fillet, shade, opening, height
  and lip; the lamp's shade the same per shade. An empty list marks nothing (a lip that isn't
  there). A mark whose settings include on/off ones that apply gets a bar of them instead (tap
  one to flip it; the bar's name leads to the settings): the sections' pattern switches. On/off
  settings marked `@mark` are on their marks' bars only, not on the part's.
- Commands: `addPart(component, name, values)` adds a `part` line after the last one;
  `removePart(name)` removes it, with every part mounted on it; `setBetween(outer, count)` writes
  that many blended parts between a part and the one it's mounted on (written again, each keeps
  its own blend-only settings, `when shape = "blend"`: its fine tuning) (the lamp's shades in
  between, [lamp-builder.md](lamp-builder.md)).

### Project header, presets and conversation
These statements make one file a complete project (decided 14 Oct 2026). `project`, `printer`
and `note` work today; `preset` comes in Phase 1c and `conversation` with the agent (Phase 2):

```
easycad 0.1
project "E27 wavy lampshade"                 # name shown in the library and window title
printer "Ginger G1"                          # default printer profile for print/gcode
note    "Tested 12 Oct: fit -0.2 is snug"    # free notes, any number of lines

preset "tall"  { height = 240 mm, waves = 12 }   # named sets of settings
preset "test"  { height = 40 mm }                # quick test print

conversation {                               # optional; the engine ignores it
  … the agent chat, stored so it can continue later …
}
```

- **Opening a project** evaluates the recipe with the saved values and shows its settings
  window.
- **Moving a slider** rewrites only that setting's value in its `param` line; comments, layout
  and everything else stay exactly as they were. Saving the project saves that text.
- **Choosing a preset** (later) changes only the values.
- A saved project file may also hold the 3D view's custom colours, in a comment line
  `#~ colors {…}` before the recipe (each part's colour and opacity, the light, the bulb). The engine
  ignores it as any comment; the app reads it when the file opens.
- **The printer's settings belong to the project** (23 Nov 2026): the file keeps them in a
  comment line `#~ printer {"printer": "p1p", "settings": {"filament.nozzle": 215, …}}`, every
  Print tab setting of the printer the recipe's `printer` line names, by key. Opening the file
  uses them, each checked and kept in its range as in the Print tab (a setting of another
  printer, or an unreadable line, is left out). Nothing is kept per device: a new project from a
  template (which has no such line) starts from the printer's defaults, and the project left
  open keeps its own when the page reloads.
- **The Render's batch plan** (28 Nov 2026): a comment line `#~ batch {"sources": […],
  "setups": […]}`, the batch setups saved from this project, each with its render settings and
  the recipe (with its values) that makes its picture (`docs/rendering.md`, "The batch"). The
  engine ignores it; opening the file adds the setups to the Render's batch.
- **"Save settings"** writes the values and the printer settings (the Print tab's and the export
  scale, as the `#~ printer` line holds them; since 15 Dec 2026), without the recipe, in a small
  `.json` like EasyGCode's. "Load settings" puts both back into the open project; an older file
  without printer settings leaves the Print tab as it is.

---

## 3. Meaning

- **Order doesn't matter, names do.** The file is a graph, not a script. Lines can be in any
  order (the formatter, Phase 1c, will keep them in dependency order). Loops are an error:
  "`a` depends on itself (a → b → a)".
- **No mutation, no loops, no I/O.** Repetition comes from lists. Randomness (later) always
  takes a seed (`random(seed: 7, count: 20)`), so the same file always gives the same result.
- **List replication** (Grasshopper/Dynamo style):
  - every node input is *item* or *list* access;
  - an item input that receives a list makes the node run once per item;
  - with several lists, the longest-list rule applies (the shorter list repeats its last item);
  - `cross(a, b)` gives all combinations (later);
  - operators replicate too: `twist * t` with a list `t` gives a list;
  - list inputs (`loft(curves)`, `polyline(points)`) take the whole list;
  - a list of lists works like a Grasshopper tree: a list input runs once per inner list
    (`count([[1, 2], [3]])` is `[2, 1]`), and `flatten` makes it one list;
  - a point input reads `[x, y, z]` as one point, and runs once per point for a list of them.
- **Records** (later): nodes with several outputs return records. `b = bbox(vase)` gives `b.min`,
  `b.max` and `b.size`; `d = divide(curve, count: 20)` gives `d.points`, `d.tangents` and
  `d.params`. In the graph they are separate output ports.
- **Fields** are numbers that vary over space: `distance(curve)` is how far each point is from
  a curve, and `fade(d, inside: …, outside: …)` turns a distance into a 0..1 weight. Arithmetic
  and the number steps (`min`, `clamp`, `sin`, `smoothstep`, …) work on fields point by point, so
  `line * (1 + near)` is a field too. A step that takes a field (`spiral`'s spacing, `wave`'s
  amplitude) reads it at every point it makes. That's how one setting can affect only part of a
  shape, like Grasshopper's attractors.
- **`x`, `y` and `z` are fields** too: each point's own coordinates. Given a field, the
  transforms work point by point:
  - `move(c, z: 0.1 * x)` tilts a flat curve into a slope;
  - `rotate(wall, z * 0.5)` twists 0.5° per mm of height;
  - `scale(wall, 1 + 0.002 * z)` flares a wall upward.

  In Grasshopper you would Deconstruct Point, do the maths and Construct Point again; here the
  expression is the maths. `sample(field, point)` reads a field's value at one point.
- **Errors belong to nodes.** Syntax errors point to a line and column. Mistakes in a step
  ("circle: `r` must be more than 0, got -10") mark that step; steps that need it are skipped
  quietly; everything else still runs and draws. Typos get a suggestion ("unknown name
  `hieght`; did you mean `height`?").
- **Formatting is canonical** (Phase 1c). `easycad fmt` aligns parameter blocks and normalises
  spacing while keeping comments. Agent edits and human edits always look the same, which keeps diffs
  small.

---

## 4. The graph view (removed)

From 15 Oct to 1 Nov 2026 a Graph tab drew the recipe as Grasshopper-style components and
wires and edited the text through engine commands. It was removed to streamline the app (1 Nov,
see `devlog.md`): recipes are edited in the settings window, the Recipe tab and the chat. The
one command left, naming the printer, is `easycad_lang::set_printer`.

---

## 5. What the agent gets

The system prompt contains:
- this language summary;
- a **node catalog generated from the code**, so it's always in sync;
- a few examples.

A catalog entry looks like:

```
loft(curves: List<Curve>, degree: Count = 3, closed: Bool = false) -> Surface
    Skins a surface through section curves in order. Sections should share direction and seam.
    See also: sweep, ruled, cap.
```

Details beyond the summary come on demand through the `node_docs` tool, so the prompt stays
small as the library grows.

---

## 6. Node library

### 6.1 Available now (v0.1)

Lengths are in mm and angles in degrees. The app's Recipe tab shows the full catalog with every
input (it's generated from the code, `crates/core/src/nodes.rs`, so it can't go stale).

| Group | Steps |
|---|---|
| Numbers & lists | `range(start, end, count)` evenly spaced numbers, both ends included · `snap(x, to, least)` (the nearest whole number of `to`s: `snap(width, 2 * line)`) · `series(start, step, count)` · `random(count, low, high, seed)` (the same numbers for the same seed) · `count(list)` · `item(list, index)` (wraps: -1 is the last) · `reverse(list)` · `shift(list, offset)` · `flatten(list)` · `pick(test, yes, no)` (`yes` when the test is true or a number other than 0: `pick(line, line, 2.4 * pitch)` is "0 means auto") · `require(value, test, message, warn)` (a recipe explaining itself: `value` passes through when the test holds (true, a number but 0, or a list whose items all hold; a field is refused); otherwise the line is an error that reads exactly your message, or with `warn: true` a warning. Steps that read a failed `require` are skipped, so guard the value a failing step needs and the message is the only complaint: `fl_z = pick(…) |> require(1 - is_bell * too_wide, "This bell is wider than it is tall: raise the transition height or lower the opening")`) · `index_of(list, value)` (where a value is, counting from 0: `item(pitches, index_of(sizes, size))` looks a dropdown up in a table) · `sum(list)` · `accumulate(list)` (running totals: layer heights in, layer positions out) · `bounds(list)` ([smallest, largest]) · `graft(list)` (each item in a list of its own, so a whole-list step runs once per item) · `graph(xs, ys, x, smooth, level)` (a table through the points (x, y), in any order, read at `x`; straight between them, or with `smooth: true` a smooth curve that never overshoots them and is level at both ends; `level: false` reads it exactly as a list setting's graph draws it, the ends free (two points a straight line); a field for `x` gives a field: Graph Mapper) · `table_graph(rows, x)` (a smooth graph through a table's rows, each saying how the curve passes its point: `[x, y]` smooth, exactly as `graph(…, smooth: true)`; `[x, y, 1]` a sharp corner; `[x, y, 2, slope_in, slope_out, arm_in, arm_out]` its own tangents (y per x) with arms as a share of the span to each neighbour, 0 to 0.5, 1/3 a smooth graph's: a profile drawn with handles, the Coil's sides; Graph Mapper's Bezier) · `lerp(a, b, t)` · `remap(value, from_low, from_high, to_low, to_high)` · `min(a, b)` · `max(a, b)` · `clamp(value, low, high)` · `mod(a, b)` · `abs(x)` · `sqrt(x)` · `round(x)` · `floor(x)` · `ceil(x)` · `sin(angle)` · `cos(angle)` · `tan(angle)` · `asin(x)` · `acos(x)` · `atan(x)` · `atan2(y, x)` · `exp(x)` · `ln(x)` · `sign(x)` · `smoothstep(t)` (an S-curve from 0 to 1) · `greater(a, b)` and `less(a, b)` (1 or 0: masks and tests, `greater(z, 2)`). The maths steps (from `lerp` on) also work on fields |
| Fields | `x`, `y`, `z` (each point's coordinates) · `distance(to)` how far each point is from a curve (negative inside a closed one; exact for circles) or from a point · `nearest(curves)` how far from the closest of several · `fade(distance, inside, outside, band)` 1 on the curve, easing to 0 `inside`/`outside` mm away (EasyGCode's spiral-disc falloff) · `lean(wall)` how far a wall leans from vertical at each point, in degrees (positive: an overhang) |
| Points & planes | `point(x, y, z)` · `vector(x, y, z)` · `plane(origin, normal)` · `sample(field, at)` (a field's value at a point) · `scatter(width, height, count, seed, relax)` (points spread evenly but irregularly over a rectangle: blue noise, EasyGCode's spike placement, its candidates and spacing pass exactly) |
| Curves | `subdivide(curve, length)` (points added along its sides, corners kept; `length` can be a field: finer near something) · `circle(r, tolerance)` (with a tolerance, enough points that no flat strays more than that from the true circle, EasyGCode's chord rule) · `ellipse(rx, ry)` · `superellipse(rx, ry, exponent)` (EasyGCode's squircle) · `rectangle(width, height, radius)` · `arc(r, start, end, tolerance)` (with a tolerance, EasyGCode's chord rule, at least 12 segments) · `vertices(curve)` (its points, as a list) · `line(start, end)` · `polyline(points, closed)` · `interpolate(points, closed)` (smooth, through every point) · `catmull_rom(points, closed, samples)` (EasyGCode's spline) · `polygon(sides, r)` · `star(points, outer, inner)` (sharp corners) · `smooth(curve)` (a cubic spline through every point) · `spiral(outer, spacing, tolerance, min_samples, start, turns)` (a flat spiral: from the centre out to the whole turn nearest `outer`, `spacing` can be a field; or exactly `turns` turns from radius `start`) · `interlock(spiral, bumps, width, stretch, smooth, touch)` (wiggles spread-apart turns so each bump meets the next turn's dip; `stretch: r` then fits the whole spiral a hair wider, every turn alike, to end exactly `r` from the centre, to run straight into a wall that starts there. It is done after the wiggles are solved: stretching the spiral first makes them alternate big and small. `smooth: true` solves the wiggles evenly along the spiral, so they ease in and out and run through the seam without a kink (off: EasyGCode's per-angle solve, line for line), and then `touch` sets how far apart the bumps meet, as a fraction of `width`: 1 one line width, 0.5 half, the beads pushed into each other) · `tween(a, b, t)` · `offset(curve, distance, mitre, trim)` (the distance can be a field; `mitre: false` moves each point along its corner's bisector, as EasyGCode offsets brims; `trim: true` then cuts out the loops that makes at notches tighter than the distance) · `fillet(curve, radius)` (corners rounded with arcs) · `simplify(curve, tolerance)` · `subcurve(curve, start, end)` · `join_curves(curves, tolerance)` · `divide(curve, count)` (points) · `evaluate(curve, t)` (a point) · `tangent(curve, t)` and `normal(curve, t)` (directions; the normal is outward on a closed curve) · `closest(curve, point)` (where along it) · `centroid(curve)` · `length(curve)` · `flip(curve)` · `seam(curve, t)` · `resample(curve, count)` · `rings(curve, spacing, inset)` (rings inside an outline, EasyGCode's ring fill) · `link_rings(rings, style, width)` (rings joined into one line: `"staircase"`, `"zipper"` or `"spiral"`; a spiral from the centre out keeps one pitch all the way in, its opening only as much of a turn as the middle left over needs (it starts that far back round), and ends on its outermost ring's seam, so ring the fillet's foot itself and the bottom runs straight into the wall) · `leg_rings(count, width, legs, leg_rings, tip, fillet, seam, spread, spread_gap, spread_at, spread_r1, spread_r2, drop, tolerance, outline)` (concentric rings whose outer `leg_rings` run out along the `legs` directions as hairpins, filleted, with round tip caps, linked by a staircase or zipper seam: EasyGCode's bend stool seat point for point; `spread` (0..1) widens the hairpins' gaps near where the legs bend, and each point's z is how far it was spread, to sink it with a field; `outline: true` gives the outermost ring as one closed outline) |
| Transforms | `scale(geometry, factor, x, y, z, center)` · `rotate(geometry, angle, axis, center)` · `move(geometry, x, y, z)` (all three take fields: per point) · `mirror(geometry, plane)` · `place(geometry, z, flip, x, y, tilt, turn)` (a part where it goes in an assembly: turned over about X with `flip`, tilted about X, turned about Z, moved; a toolpath is only shown there and still prints as it is) · `project_along(geometry, plane, direction)` · `center(geometry)` (centred on the bed together, `center(rotate(c, 45))`). They work on curves, surfaces, points and planes. On toolpaths, only what keeps layers level: fixed moves and scales, turns about the vertical, mirrors through upright planes |
| Folding sheets | `sheet(outline, thickness, radius, k, line, name)` (a flat base, as sheet metal) · `flange(sheet, on, side, angle, length, width, align, at, before, round, name, joint)` (a bend and a flat piece on a face's side; lists of sides, or of angles and lengths) · `flat(sheet)` (the flat pattern's outline) · `bend_lines(sheet)` · `hinge(sheet, thin, reach, level)` (a field: how thick to print, thin along the bends) · `fill(outline, line, style, gap, seam, outward, rings, holes, across, edge)` (any flat outline, holes too, filled with its own offset lines, one line for each; they part round a bolt hole, or `holes: "rings"`; `across: bend_lines(s)` takes them over the long bends instead of along) · `fold(what, amount, sheet)` (the sheet folded, or its toolpath shown folded: it prints flat) · `joints(sheet, amount, flat, diameter)` (where joined ends lie, checked). How they work together: [folding-sheets.md](folding-sheets.md) |
| Surfaces | `loft(sections)` (smooth through the sections; each section's first point is its seam) · `cap(surface)` (flat ends: a solid) · `extrude(curve, height)` · `revolve(profile)` (about the Z axis) · `thicken(surface, thickness)` (the wall made solid, `thickness` thick centred on the surface: the printed wall for a STEP or STL export; exact for a surface of revolution) · `contour(surface, layer, pace, steep, pivot, across)` (flat layer curves, as `vase_spiral` prints them; with `pace` (0 to 5), closer where the wall leans: EasyGCode's overhang-paced layers (past 1, closer than the lean asks, never under 5 % of the layer), and with `steep` that pace scaled by (lean / `pivot`)^steep, less on shallow overhangs and more on steep ones; `layer` can be a field of height, so layers ease from thin to thick; `across: true` paces each point by its own lean down its line of the surface: straight, the full layer; leaning, closer; not flat. Every line takes the same number of turns, so the lines that lean fall behind and end short of the top section; `flat_top: true` ends it flat, the other lines making up the difference where the surface leans) |
| Toolpaths | `toolpath(curves, width, layer, speed, flow, layers, layered)` (prints any curves as drawn, in order; counted a layer per curve, or `layers:` for a hand-built spiral climbing many; `layered: true` for curves given layer by layer: one starting exactly where the last ended carries straight on (no travel), and one starting at least half a layer above where its layer started begins the next, so layers are counted, commented in the G-code and the part fan comes on after the first; a curve carrying its own bead, as `thread_shade`'s, prints each move for its point's width and layer) · `vase_spiral(wall, layer, width, speed, flow, flat_top, steady_start)` (EasyGCode's vase mode: start ramp, whole layers, a flat closing turn or an open top) · `vase_turns(turns, layer, height, width, speed, flow)` (vase mode where each turn has its own shape: turn k follows the k-th closed curve as drawn, climbing `layer` by how far along its own length it has come, so a shape that changes at once (the coat hanger's pockets) prints as drawn; the last curve repeats; extrusion ramps up over the first turn, its long moves cut to a line width; stops part way round at `height`, an open top: EasyGCode's coat hanger, [coat-hanger.md](coat-hanger.md)) · `spiralize(layers, width, speed, flow, flat_top, ramp, steady_start, seam_ramp)` (vase mode through any stack of closed layers, flat or tilted; each move extruded for its own layer height; `ramp: false` carries on from a printed bottom at full extrusion; `seam_ramp` (mm) climbs to the next layer only over that stretch after the seam, an S-curve, every turn level after it, the closing stretch only over the ramp, fading out: layer by layer in one line, the seam moved with `seam`) · `helix(circle, pitch, height, width, speed, flow, steady_start)` (vase mode around a circle, exactly one pitch per turn to exactly the height: EasyGCode's thread connector) · `vase_revolve(profile, layer, width, speed, flow, bead_layer, tolerance, seam, flat_top, steady_start, surface, ramp)` (vase mode around the Z axis following a profile of revolution, turn by turn: rise, width and flow can be fields read once per turn; EasyGCode's lampshade; `bead_layer` (0: the rise) extrudes each turn for that layer height instead of its rise (layer-height compensation: a squeezed rise, the full bead), a number or a field read once per turn (a shade at its own layer height); `flat_top: false` leaves out the flat closing turn, so the spiral stops on the rim at full flow, its last turn at the same pitch as the rest and only as far round as it takes to reach the top; `ramp: false` leaves out the ramp turn: the first turn follows the profile from its first point at full extrusion, carrying on from a printed bottom (the Fruit bowl's fillet, as `spiralize`'s); `steady_start: true` keeps the extruder at the set flow through the first turn, each move faster as its bead is thinner, never faster than the printer's travel speed: for pellet extruders, which can't follow a ramp; every vase step has it; `surface: true` slices along the surface instead of by height: each turn steps its `layer` along the profile's own length, the fields read z as the distance along the profile, and a profile that runs flat prints as rings side by side, or comes back down (a wall past 90°, for a robot arm: by height that's an error); experimental, off by default) · `thread_shade(profile, height, wing, path, path_len, entries, wing_zone, max_overhang, tip_gap, neck_gap, wall_gap, pin_gap, rotation, socket_d, engagement, grip, hide, socket_h, top, crease, z_by, line, layer, step, strength, steep, pivot, scale, output, wall_line, wall_layer)` (the Thread Lampshade Sketcher's pendant as one line, point for point: an outer wall following `profile`, wings turning in at `entries` points and running round middle and inner rings that thread onto the socket in the grip; every point's height from its angle, so every ring is a true helix one `layer` a turn; overhang compensation by layer height on the outer wall; `wall_line`/`wall_layer` a thinner bead for everything but the thread, which grows into its own before the grip; `output: "path"` the line (a layer below the nozzle, carrying each point's bead, for `toolpath`), `"wall"` the outer wall, `"info"` its numbers for the checks; the Petal template, [petal.md](petal.md)) · `petal_glass(profile, height, diameter, bottom, overlap, line, layer, step, output, tolerance)` (the Petal's wings round a glass, one line a layer: a straight outer wall rising a layer a turn, and at each of two entries the Petal's slot and wing loop, the wings reaching all the way round with their tips overlapping by `overlap`, so the inner rings close into the glass's wall, its inside following `profile` from the bed to the top; a flat spiral on the bed inside the inner ring for the bottom; `output: "path"` the lines (each carrying its bead, for `toolpath`), `"inside"` the inside for `revolve`, `"info"` its numbers for the checks; the Champagne glass template, [glass.md](glass.md)) · `weave(curve, line, layer, height, share, turn, top, output)` (a line drawing printed as one continuous line, a wall one bead wide: back and forth along the stroke a layer a pass, climbing over the last `turn` before each end and turning back on itself, no travel; each crossing passed twice a pass is shared: the first passage to arrive dips and lays `share` of the layer, the second runs across on top, the roles swapping every pass so the strands interlace, the last pass putting `top` (`"later"` or `"earlier"`) on top; every move extrudes what's empty under the nozzle (a height map of the passes so far), so nothing is laid twice; `output: "path"` the passes (each carrying its moves' beads, starting where the last ended) for `toolpath(…, layered: true)`, `"info"` [passes, crossings, tightest bend, length, thinnest and thickest bead]; the Ampersand logo template, [logo.md](logo.md)) · `stack(path, count, lift, wipe)` (the same layer `count` times; the travel back `lift` layers up, 0 straight over, or with `wipe` one straight move to that far above the next start and down) · `join(paths, clear, wipe, link)` (one after another, each with its own settings; up, over and down between parts, at least `clear` above the bed, or a wipe; parts that meet carry straight on; `link: true` prints the step to each next part with that part's bead, all one layer: rings stepping out, each at its own height) · `bead(path, width, layer)` (the same moves extruded for another bead; fields are read at every move, so a bead can blend from one size to another, with each move's extrusion and, at a set flow, its speed following) · `tilt(path, max, smooth, bed, bead)` (for a robot arm: the nozzle along the wall instead of upright, at most `max` from upright, averaged over `smooth` mm of path and growing from upright on the bed to `max` at `bed` mm up; each move's bead becomes its gap along the nozzle, so a wall sliced with overhang compensation by layer height gets its full bead back, never more than its layer height (`bead: false` keeps the beads, for a toolpath already extruded for the full layer); put it last; only the robot's program uses it, [printers.md](printers.md)) · `adjust(path, speed, extrude)` (speed and extrusion by zone, from fields) · `slow_overhangs(path, by)` (slower where overhang compensation by layer height squeezed the layers: each printing move's speed × (1 − `by` · (1 − rise / layer)), the rise the real gap under the nozzle as the deposit simulation finds it, the layer the move's bead height or its part's layer, whichever is more; `by` 0 to 1: a turn squeezed to 5 % runs at 5 % with 1, at 52.5 % with 0.5; full layers, travels, moves on the bed and moves easing the flow in or out (a spiral's start and closing turns) keep their speed; at a set flow the flow drops with the speed, so the bead stays the same; every template with layer-height compensation has it as Overhangs → Slow down with it, off by default; a recipe that knows its squeeze can multiply its flow by `1 - by * (1 - squeeze)` instead, as the lamps and the fruit bowl do) · `min_layer_time(path, seconds, ease, slowest)` (slower where layers are quick, so each gets `seconds` to cool before the next: per printing move, how long ago the plastic right under it was laid (no layer counting), slowed to the wanted time, eased in from `ease` seconds (at most `seconds`: a hard minimum) and smoothed along the path, never under `slowest` (0 to 1) of the speed; the printers' Min layer time setting does the same for every print, [printers.md](printers.md)) · `lift(path, z)` (every point raised by `z` mm, 0 to 500, a field read at each point, each move's extrusion as it was: the same bead from higher up, squeezed less, bonding more weakly; the same lift for a band only loosens its first layer, so to loosen every layer the lift grows by the same amount each layer, `0.6 * clamp((z - 200) / layer, 0, 200 / layer)`, the layers above carrying on at the raised height; the coil lamp's released layers) · `nudge(path, x, y)` (every point moved sideways by `x` and `y` mm, -100 to 100, fields read at each point, its height and plastic per mm as they were: a line swung in or out at one place of one turn; the coil lamp's bumps) · `accelerate(path, acceleration, decelerate)` (speed that ramps up instead of jumping; `decelerate` (mm/s², `true` for the same rate) also eases down into slower moves (then `acceleration` may be 0: up at once), and between slow parts too close for the full speed only gets as fast as it can: the coat hanger's corners and hooks) · `beads(path)` (the printed beads as solids, for an export: each unbroken run of printing moves one tube with flat ends, its cross-section the bead's (width × layer height, rounded at the sides, its top at the nozzle, never below the bed), mitred at corners; a placed toolpath's beads are where it's shown, so an assembly exports as it stands; STL (a part's beads are too many triangles for STEP)) · `slow_bends(path, speed, radius)` (no faster than `speed` × the part's speed wherever the path bends tighter than `radius` in plan, at either end of a move; straight stretches and slower moves keep theirs: the coat hanger's corners and pockets) · `skip(path, where, step)` (gaps, a negative Boolean: where the field `where` is more than 0.5 the line doesn't print but travels straight on at the printer's travel speed, each move cut exactly where it crosses in and out (read every `step` mm, then to 1e-6), so a hole through a wall is clean and the line prints again right at its edge: the Pedestal table's screw holes, [pedestal-table.md](pedestal-table.md)) · `fan(path, level)` (part fan levels by zone) · `dwell(path, at, seconds)` (pauses) · `temperature(path, nozzle, up, mid, down, at_end)` (new heater temperatures before the path prints or after it; nothing given is the printer's own) · `wait_temperature(path, nozzle, up, mid, down, cool, at_end)` (waits until hot or cool enough, within 2 °C) · `speed_override(path, percent, at_end)` and `extrusion_override(path, percent, at_end)` (the printer's `M220` and `M221`: EasyGCode's foaming) · `brim(path, lines, width, layer, flow, extrusion, clear)` (a brim for any print: `lines` rings round the toolpath's first turn, whatever its outline, outermost first, the innermost touching the first bead, printed first as a print aid and joined on; each 0 setting is the path's own (width, the first bead's layer, flow), `extrusion` its plastic (110 %), `clear` the travel height to the path (0: twice the brim's layer); for a pellet extruder also the start, the plastic getting going on the brim: the Coil's Start group) · `aid(path)` (a print aid, a brim or a skirt: printed and shown as before, but not part of the object, so the Plan leaves it out, the collision check ignores it and its layers aren't counted) · `spikes(path, at, width, length, angle, out_speed, tip_speed, in_speed, dwell, bead_width, bead_layer, close, base_fillet, tip_fillet)` (EasyGCode's staples; out level from the path, its full length on a rising spiral; `bead_width`/`bead_layer` extrude the spike's three moves for a bead of its own, EasyGCode's spike extrusion override; `close` (0 to 1) moves where the way back ends, from a width on (0, EasyGCode's) to the point where the spike left the wall (1 or `true`), the wall carrying on from there; `base_fillet` rounds its corners at the wall at the wall's speed, `tip_fillet` the tip's at the tip's, half the width a round tip) · `spokes(path, height, count, width, inner, angle, layers, layer)` (spokes into a path round the Z axis where it first reaches `height`, spread over the turn after: in to near the middle half a line to one side, round, back out the other side, flat at `height`: a cross tying a vase's bottom to its wall; by default as long as keeps their tips a bead apart (w / sin(180°/count) from the axis; one spoke runs across to the opposite wall); with `angle` (degrees from +X) the first goes where the path next passes it, so spokes at several heights stack; `layers` sets, `layer` apart, up) · `spiral_tie(path, height, width, count, layer)` (a second bottom in one line where the path first reaches `height`: rings in to the middle against the path's way, round, back out between them, into the wall; `count` of them, `layer` apart, up) · `wave(geometry, amplitude, count, phase, bump, gap)` (on a toolpath, curve or surface; the amplitude can be a field; `bump` (0: the sine, in and out) makes every half-wave a bump pushing only out, sin^bump along it, with `gap` (a share of the half-wave, 0 to 0.9, a field) flat round its ends: scallops held on the line between them, and a fractional count moves them round every turn so they cross (the Fruit bowl's scallops); on a toolpath only the moves it reaches are split, each into as many pieces as give a wave 12 points by how far round it turns, and an amplitude of 0 leaves it as it is: the lamps' patterns, [patterns.md](patterns.md)) |

**For Grasshopper users.** The steps are named after Grasshopper's components, in lower case
(each step's description in the app gives the component it matches):

| Grasshopper | EasyCAD |
|---|---|
| Number Slider, Boolean Toggle, Value List, Panel | `param` lines: slider, toggle, dropdown, text |
| Construct Point, Vector XYZ, Plane Normal | `point`, `vector` (or `[x, y, z]`), `plane` |
| Deconstruct Point, Evaluate Field | the fields `x`, `y`, `z`; `sample` |
| Range, Series, Random, List Item, List Length, Reverse List, Shift List, Flatten | `range`, `series`, `random`, `item`, `count`, `reverse`, `shift`, `flatten` |
| Remap Numbers, Expression | `remap`; any arithmetic inside an argument |
| Circle, Ellipse, Rectangle, Arc, Line, Polyline, Interpolate, Polygon | `circle`, `ellipse`, `rectangle`, `arc`, `line`, `polyline`, `interpolate`, `polygon` |
| Tween Curve, Offset Curve, Divide Curve, Evaluate Length, Length, Flip Curve, Seam, Rebuild | `tween`, `offset`, `divide`, `evaluate`, `length`, `flip`, `seam`, `resample` |
| Move, Rotate 3D, Scale / Scale NU, Mirror, Project Along | `move`, `rotate`, `scale`, `mirror`, `project_along` (and they take fields: an attractor per point) |
| Loft, Cap Holes, Extrude, Revolution, Contour | `loft`, `cap`, `extrude`, `revolve`, `contour` |
| Offset Surface (solid) | `thicken` |
| Graph Mapper, attractor definitions | `smoothstep`, `fade`, `distance` and arithmetic on fields |
| Pick'n'Choose, Member Index, Mass Addition, Larger Than / Smaller Than | `pick`, `index_of`, `require`, `sum` and `accumulate`, `greater` and `less` |
| Fillet, Reduce, Sub Curve, Join Curves, Evaluate Curve, Curve Closest Point, Area (centroid) | `fillet`, `simplify`, `subcurve`, `join_curves`, `tangent` and `normal`, `closest`, `centroid` |
| Populate 2D | `scatter` |

Not there yet: data trees beyond nested lists, Brep solids and booleans, Sweep, Pipe, curve
booleans, Graph Mapper's curve editor, and clusters (§7).

**For EasyGCode users.** Every EasyGCode project can be built from these steps; which step does
what, project by project, is in [easygcode-coverage.md](easygcode-coverage.md). The thread
connector and the spoon ship as templates whose G-code is identical to EasyGCode's.

### 6.2 Planned (≈ 40 nodes for Phases 1–3)

| Group | Nodes |
|---|---|
| Numbers & lists | `cross`, `zip`, `cull`, `sort`, a `graph` from a drawn curve |
| Points & transforms | `orient`, `linear_array`, `polar_array`, `grid_points`, `closest_point` |
| Curves | `fillet`, `join_curves`, `explode`, `curve_curve` (intersections), `trim`, `split` |
| Regions (2D) | `region`, `region_union`, `region_difference`, `region_intersection` |
| Surfaces | `sweep`, `pipe`, `thicken`, `isocurves`, `surface_point` |
| Solids | `box`, `cylinder`, `sphere`, `union`, `difference`, `intersection`, `hull`, `split`, `bbox`, `volume` |
| Shape → curves | `spiral_on`, `offset_rings`, `unroll` |
| Toolpath & G-code | `printers`, `order`, `travel`, `ramp`, `brim`, `infill`, `overhang_comp`, `check_print` |

Done since the first plan: `series`, `random`, `remap`, `flatten`, `shift`, `point`, `vector`,
`plane`, `mirror`, `line`, `polyline`, `arc`, `ellipse`, `rectangle` (with rounded corners),
`interpolate`, `offset`, `divide`, `seam`, `flip`, `extrude`, `revolve`, `contour`,
`project_along`, `spiralize`, and the toolpath steps with G-code export. For EasyGCode's
projects (17 Oct 2026): `sum` (and `accumulate`), `fillet`, `join_curves`, `closest`,
`offset_rings` (as `rings` + `link_rings`), `overhang_comp` (as `lean` + `adjust`, and
`contour`'s `pace`), `ramp` (as `accelerate`), and more: `pick`, `index_of`, `greater`, `less`,
`scatter`, `superellipse`, `catmull_rom`, `simplify`, `subcurve`, `tangent`, `normal`,
`centroid`, `center`, `helix`, `bead`, `fan`, `dwell`, `spikes`.

The printing nodes and how they chain are described in
[toolpaths-and-skills.md](toolpaths-and-skills.md).

---

## 7. Not in v0 (on purpose)

| Feature | Plan |
|---|---|
| User-defined functions | Later: `def leg(h, r) = …`, like Grasshopper clusters |
| Importing other files | Later: `use "parts/hinge.easycad"` |
| Full data trees | Nested lists work as branches (a list input runs once per inner list; `flatten`). Full trees with paths only if real definitions need them |
| Loops, mutation, file/network access | Never |

---

## 8. Open questions

1. **Name and extension.** `.easycad`? (`.ecad` is ambiguous with electronics CAD.)
2. **`|>` pipes vs method chaining** (`base.scale(0.8).rotate(twist)`). Both map to the same
   graph. Pipes make the dataflow explicit; methods feel more familiar. Supporting both is
   cheap.
3. **Variants.** Store named parameter sets ("small", "large") in the file, or as separate
   files?
4. **How much Grasshopper naming to borrow.** Familiar names (`divide`, `loft`, `cull`) help you
   and the agent. Grasshopper's abbreviations (`DivCrv`) don't.
