# The lamp builder: shades that screw into each other

The owner's idea (8 Nov 2026), read back and agreed: every vase-mode wall is a thread on both
faces (one bead a turn, one pitch a turn). So a shade can screw onto the outside, or into the
inside, of another shade's straight section, going up or down, and the new shade's own
straight ends take more shades in turn: a sandbox of shades, planned on screen, each printed on
its own, without asking the AI.

## Decisions (8 Nov 2026)

| Question | Decision |
|---|---|
| Pitch | One for the project: the layer height, which is the socket's thread pitch (E27 2.5 mm, E14 2 mm, or the custom socket's). |
| Line width | One for the project. |
| Fit | Two settings: the socket's thread, and every shade-to-shade thread. |
| Joint length | Per shade: its straight start (the holder that screws on) and its straight end. A global setting overrides every joint's length. |
| Up and down | As printed: z up from the main shade's throat on the bed. |
| The first shade | On the socket, or on a custom thread (a tube with no socket: the custom socket). |
| What connects | A shade's straight start and straight end, inside and outside. A long tube can hold several shades, each sitting further along it. |
| Assembly order | Not checked. Only collisions are. |
| Printing | Each shade is its own G-code file, printed alone in the middle of the bed. |
| Shades in between (5 Dec 2026) | A setting on the outer shade, "Shades in between": that many shades are written between it and the shade it's on, each threaded on the one inside it, its curve a tween of the two (by arc length, as Grasshopper's Tween Curve), its numbers part way between theirs. They stay live: change the inner or outer shade and they follow. |
| New shapes | Tube, bell in-out (opens and closes again; optionally straight for a while at its widest, `widest_len`), cone in-out (straight lines out and in; the same straight band, and its corners at the widest rounded, `widest_fillet`). Tube with wings (15 Nov 2026, [tube-with-wings.md](tube-with-wings.md)): its straight start screws on, the wings stop at its straight end. |

## How it fits the thread

As the salt shaker's lid (which threads in practice): a shade on the outside of another's
straight section runs its nozzle `line + fit` further out; one on the inside, `line + fit`
further in. Both are printed one bead a turn at the same pitch, and the same way round, so the
threads match; a shade printed the other way up is the same helix turned over, still the same
hand. On the socket, as today: `(thread diameter + socket fit + line) / 2`.

## How it's built

### 1. Components and parts in the recipe language

A project holds one **component** (a recipe within the recipe: settings, steps, outputs) and
any number of **parts** made from it, each with its own settings:

```
component shade "Shade"
  param shape = "cone" of ["tube", "cone", ...] "Shape" @ask
  input mount = socket "Mounted on"
  ...steps...
  port end_out = [...] "End, outside"
  print place(path, z: z0, flip: down)
  show placed_wall
end

part main = shade()
part tube = shade(mount: main.end_out, direction: "down", shape: "tube", length: 300 mm)
```

- A part's settings are the component's settings, named `part.setting` (`tube.shape`), with
  the values given in its line; the rest keep the component's defaults. Moving a slider writes
  the value into the part's line (or adds it there), touching nothing else.
- An **input** is a setting whose value is another part's **port** (`main.end_out`); the
  settings window shows it as a list of the ports there are.
- A **port** is a named output, a place another part can be mounted, with a label. For the
  lamp it's `[radius, height, inward, length, kind]`: the radius the next shade's straight
  section runs at (the thread's fit already in it), where the straight section ends, which way
  it runs from there, how long it is (0: no port), and whether it's the socket.
- Every name inside the component is the part's own; settings and steps outside it are shared
  (the socket, the layer height, the line width, the fits, the flow).
- The engine expands the parts into one ordinary recipe before it runs, so everything else
  (steps, errors, the settings window, printing, the agent's edits) works as before.
- `@ask` settings are the choices a new part comes with (the shape, which way it goes): in the
  Plan a `direction` choice is one add button per way, the rest start at their defaults and are
  on the selected part's bar.

Commands (the same for the buttons, the agent and the CLI): `addPart(component, name, values)`
writes a new `part` line; `removePart(name)` removes it and the parts mounted on it.

### 2. Placed toolpaths and the collision check

- `place(path, z, flip)` puts a part where it goes in the assembly, for the view only: the
  G-code stays the part as printed, on the bed. Flipped is turned over about X (the same hand
  of thread, not a mirror image).
- Each shade exports its wall's surface as STEP (exact, no thickness), `<part>-shade.step`,
  where it goes in the lamp, for a manufacturer who slices it their own way. The thread is
  printed by the bead, not modelled: the file's header lists the socket and settings.
- The engine checks every pair of placed parts for beads that run into each other (closer than
  three quarters of the two beads' widths, at the same height), and warns with the parts'
  names and the height. Shades screwed together sit a line plus the fit apart, so they pass;
  a tighter fit than a quarter line would be flagged.

### 3. The shade component

The lampshade's profile code, generalised:
- the start is a straight holder at the mount's radius (the throat on the socket), its length
  the shade's start length or the global joint length;
- shapes: tube, cone, bell, dome, sphere, flat sphere, bell in-out, cone in-out, own, **log
  spiral** (below); any of them with wings ([tube-with-wings.md](tube-with-wings.md)); and
  **blend**, a shade in between (below);
- an optional straight end for every shape (the spheres' lip, for all), its length the shade's
  end length or the global joint length;
- where it sits: on a port, going up or down, and how far along the straight section it sits
  (0: flush with its end);
- ports: start inside, start outside, end inside, end outside (the start's inside is taken
  when the shade is on the socket; the end's only when there's a straight end); a tube with
  wings also wings outside or inside, where its full wings take a thread
  ([tube-with-wings.md](tube-with-wings.md)).

**Shades in between.** The outer shade's **Shades in between** (0–30; also on its Plan bar,
"N between") writes that many parts between it and the shade it's mounted on (the inner one):
`outer_1`, `outer_2`, …, each mounted on the one before, the outer on the last, so the throats
step out a line plus the fit at a time. Each has the shape `blend`: its hidden inputs
`blend_from` and `blend_to` read the inner and outer shades' curves (`shape_curve`, flattened as
`[count, r…, z…]`), and its hidden `blend` (k/(N+1)) says how far along it is. The blend takes
both curves by their arc length, mixes them point for point, and moves the result onto its own
throat; its start length, fillet and the other numbers both shades give are written part way
between theirs. It's the `set_between` rewrite (`crates/lang/src/rewrite.rs`): changing the
count rewrites the parts, 0 takes them out; removing one of them lowers the count. A part
mounted on one of them has to come off first.

The blends are the base; each one can then be **fine-tuned** in its own settings: its **Blend**
(how far from the inner shade to the outer one it sits), **Opening wider by** (diameter, growing
along the curve, the throat staying), **Taller by**, and a **Bulge** (out in the middle, or in),
as well as its start length, fillet and the rest. The settings only a blend has (`when shape =
"blend"`) stay with it when the number in between changes (by name: `outer_2` keeps its tuning);
its blend is set again from its place.

The shades in between sit a line apart at the throat; higher up they only keep apart if the inner
and outer shade drift apart there. Shades of about the same height, the outer's throat shorter
(each shade leaving the one inside it a little lower, the start lengths stepping down), nest
without touching: a cone 160/200 with a 100 mm start inside a bell 400/230 with a 20 mm start,
4 between (`shades_in_between_of_a_similar_pair_nest_without_touching`). Shades of very
different heights (a 90 mm cone in a 230 mm bell) run into each other near the top, and the
collision warning says where.

**Log spiral** (5 Dec 2026, an homage to Poul Henningsen's shades): the shade is a logarithmic
spiral round the light, so every ray from the bulb meets the wall at the same angle, the
**Spiral angle** (`spiral`, default 60°; 90° would be a sphere round the light). Seen from the
light, at angle ψ from the shade's axis and distance ρ: ρ = ρc·e^((ψc − ψ)·cot γ), leaning ψ − γ
from vertical, widest where ψ = γ. It runs from the throat's corner (where the straight start
meets it, the fillet rounding it as on every shape) out to the **Opening**; there's no height
setting, the spiral decides it. An opening past the spiral's widest stops at its widest.
- **The light** is the socket's bulb: where the first shade's start opens out, less its `along`
  (which moves the holder back), plus **Light's centre** (Socket group, `light_at`; 0: the
  socket's own bulb, an A60's glass centre 56 mm past the socket face, a P45's 38.5 mm). Every
  port carries it on as its eighth number (its seventh is the socket's thread length, so the
  socket's own port, seven numbers, still marks the socket), so every shade in the lamp spirals
  round the same point.
- In the curve's frame the light sits where it ends up once the fillet has moved the curve to
  the throat: throat + fillet·tan(lean / 2) past the corner, exact for a straight wall, worked
  out three times. The rays meet the printed wall within 1.5° of the spiral angle
  (`a_log_spiral_shade_meets_every_ray_at_the_spiral_angle`).
- **Nesting:** spirals of one angle round one point are turned copies of each other and never
  cross, so log spiral shades nest without touching. **Shades in between** two log spirals are
  log spirals too: each spiral's `shape_curve` carries its opening and angle after its points, and
  a blend between two of them takes its opening and angle part way between theirs (its
  **Opening wider by** still works; **Taller by** and **Bulge** don't apply).
- PH-style: a first shade with a long start (the stem, 140 mm) and an outer one on its start's
  outside with a short start, 3 between: each throat further back along the stem, each spiral
  bigger, the tiers fanning out over the bulb as it hangs
  (`log_spirals_in_between_nest_on_the_light_past_90_on_the_robot`). Their throats sit above
  the light, so they leave the stem leaning past 90° (a little back down as printed): along the
  surface, on the robot (below).

**Past 90°** (5 Dec 2026): a wall that leans past 90° comes back down as printed. By height
that's an error saying how (slice along the surface, print on the robot); a bell or dome wider
than it is tall says so too. **Along the surface** (Overhangs, Slicing) the turns step along the
profile, so it may come back down (`vase_revolve` with `surface: true` takes such a profile), and
the shade warns that it's for the robot. What's read by height from the throat (the fillet's
blend into the shade's layer and line, the flow ramp) reads instead how far the wall has risen
and fallen. A wall that comes down past the bed is an error. **Robot arm** (Overhangs, as the
Petal's): the nozzle along the wall (`tilt`, at most 45° by default, less near the bed); beads
already full (along the surface, or squeezed by layer height) stay as they are.

The single-shade lampshade template has the same shade arithmetic (since 12 Nov 2026: every
shape, a lip on any shape, the closed end), with its own setting names (`throat`, `lip`), and
stays golden-tested against EasyGCode.
The lamp builder is a new template, **Lamp**.

### 4. The app

- **Settings:** the shared groups as today (Socket, Print, Overhangs, Brim, Joints), then one
  fold-out per shade, headed by its name and shape, with a remove button. Inside: where it's
  mounted, which way, how far along, its shape and that shape's settings, its start and end.
  "Add shade" shows the Plan, with the last shade selected.
- **Plan** (a fourth view next to Shape, Toolpath, Both; the place to work on the assembly):
  the assembly's cross-section, every shade a line as wide as its bead, in its colour (its
  custom colour when chosen; red where it runs into another; faint while hidden from the 3D
  view), its name on the left. Drawn in screen pixels: lines, labels and buttons keep their
  size; the wheel or a pinch zooms, a drag pans, a double-click or Fit fits it again.
  - **Tap a shade** to select it: a halo, the others step back, and its **bar** along the plan's
    foot: its name (its settings), its shape (a list), which way it goes (an arrow: tap to
    flip), settings, remove, its on/off settings that apply (a straight end, printed wide edge
    down) and done. Tap it again, tap nothing, or Escape, to deselect. With the Settings tab
    showing, its fold-out comes into sight.
  - **N between** (on the bar of a shade mounted on another one): the shades in between, above.
  - **Add buttons:** beside every free port of the selected shade (of the only shade, when
    there's one), one button per way a new shade can go: a `+` with an arrow up or down (the
    component's `direction` choices), on the side of the wall it screws onto (outside: to the
    wall's right; inside: to its left, towards the axis), with a stem to the spot. One tap adds
    the shade (`addPart`) with the component's default shape, its sizes scaled to where it goes,
    and it arrives selected, its own add buttons showing, so the next one is one tap more. The
    other shades' free ports are dots. Buttons are 40 px, pushed apart along the wall where
    they'd overlap. With several shades and none selected (6 Dec 2026), every free port gets a
    small round `+` (30 px, a finger's touch area round it) that opens into its pair on a tap;
    before, only dots showed there and the add buttons seemed gone. The selected shade's pairs
    fold into small `+`s the same way when they'd still cover each other (a short plan on a
    phone, 7 Dec 2026).
  - **Which ports are free** comes from the drawing: a port with a straight section, and room on
    its face for a straight start (20 mm, or the section's length) that no shade's beads lie on.
    Where one already sits (a shade at a tube's end), the new one goes further along (`along`)
    past it; a short section that's taken offers nothing.
  - **Just added**, while nothing else has changed, a new shape or way from the bar adds the
    shade afresh (from the recipe as it was before): a `cone` switched to a tube is called
    `tube`, with the tube's sizes. After that a new shape keeps the name, and brings its sizes
    for the settings the old shape didn't use.
  - **Tap a mark** (start, fillet, shade, opening, height, straight end…): its shade is selected
    and the Settings tab opens at the setting, lit up. A mark with on/off settings (each section's
    pattern switch, a straight end) gets its own bar instead: its name (its settings), its
    switches as chips, done. Tap the sections one after another to pattern several
    ([patterns.md](patterns.md)).
  - **Zoom** with a pinch (Safari's own gesture too), the wheel, or the `+` and `−` buttons at
    the plan's top right. A press that wanders less than 12 px (5 px with a mouse) is a tap.
  - **A brim** (`aid`) prints and shows in 3D, but isn't in the Plan: it's there to print safely,
    so it takes no face and runs into nothing.
  - **Taken apart:** the assembly row (under the print's, also in the Plan) plays the lamp
    apart a shade at a time, the furthest out first: each turns off its thread as a right-hand
    thread does (one pitch a turn, the pitch read from its toolpath) and then moves on, without
    turning, until the whole shade (and whatever already came off it) stands clear of every shade
    it would overlap round the axis and in height, with a space as long as its thread between them
    (at least that far where nothing's in the way). Only the shade coming off turns: whatever is
    already off keeps the angle it came off at and only rides along with the shade it was on. **Exploded** jumps to the end; played from there it goes back together.
    The Plan shows the shades where they are (no add buttons while it's apart). A view only.
    (Dragging a shade along its thread, 10 Nov, was dropped: on a phone it fought the pan.)
  - With no shade at all, one add button (up) puts the first on the socket.
  - **Cordless kit** (6 Dec 2026; the battery button under the light's): Creative Cables'
    battery kit drawn in the lamp's base, to see whether it has room. The board (Ø70, its USB-C
    port at the edge) 3 mm up on the base's floor, the 18650 cell over it (65 × 18.5), the
    button's arm out to the wall (it reaches bases 86 to 96 mm across), and the red and black
    wires (300 mm) to the socket's cable end, and no cable. The base is at the lamp's **bottom**
    or **top** as the plan draws it, on the lamp's last point there.
    Its bar checks three things: the walls' inside diameter round the kit (the board's 70 mm and
    1 mm each side in), the button (the wall at the board 86 to 96 mm inside) and the wires (300
    mm is enough, and, from the bulb end, whether they get past the socket: a shade screwed on
    the socket leaves them no room, dashed). The add buttons stay away while it shows, unless a
    shade is selected. A preview only (`wirelessKit` in `web/js/fixture.js`); the base that
    holds it is a shade of its own (a closed tube on the lamp's straight end, say), and the kit
    then sits on its disc.
    The kit takes 5 V bulbs only. When the socket's cable end faces away from the base, the
    wires have to pass the socket: turn it round (below).
  - **Turning the shade round the bulb** (14 Dec 2026): the ↓/↑ on the bar of the shade on the
    socket turns that shade over and keeps the bulb as it is (the view's `hang`, Render's
    "Shades hang", turns with it), so the shade opens away from the bulb instead of over it,
    in every view. The ⇅ button under the Plan's kit button turns the bulb alone (the shades
    into it or away from it; the Lampshade's only way, having no ↓). An old project keeps how it
    looked: only pressing ↓ changes the hang. Since 15 Dec the Lamp keeps which way the bulb
    points in its recipe (`bulb_away`, set by ↓, ⇅ and Render's "Shades hang"), so the light's
    centre (a log spiral's focus) follows the bulb out of the shade; a project from before keeps
    the Render's hang and the light inside.
  - **Socket turned round** (Socket group, `socket_turned`, 6 Dec 2026): the holder sits where it
    sat on the shade's start, end for end: its cable end into the lamp (down to a base, a battery),
    the bulb out towards the start's end. The thread is the same either way round, so the shade
    screws on as before. The fittings turn in every view (no cable in 3D: it runs into the
    lamp), and the light's centre (the log spirals' focus) moves to past the turned face: the
    holder's height (E27 55 mm, E14 45) and `light_at` the other way.
  - **Bulb** (5 Dec 2026): the bulb in the socket (the socket's own pear or a tube,
    [rendering.md](rendering.md)), chosen at the plan's top whether the light shows or not (and in
    the Render tab's Light group); the project's (kept in its file), shown in every view.
  - **Light** (5 Dec 2026, redone the same day; the rays button under the bulb button): a picture
    of where the bulb's light goes in the section, on a dark ground, like the light illustrations
    made for the Thread Lamp (`web/js/light2d.js`, worked out in a worker, `light.worker.js`).
    It covers everything the plan shows and a quarter more past its edges (6 Dec 2026; before,
    only round the lamp, so a bulb without shades lit a rectangle), worked out again when a
    pan or zoom takes the view past that.
    90,000 light particles leave the frosted glass from all over its surface (by area: a pear and
    a tube alike), each spread round its way out by the cosine law, and are **followed in 3D**
    (since 5 Dec 2026; before, in the flat section): each wall is its profile
    turned round the axis (cones' bands, rings, cylinders), so light crosses the lamp, passes
    beside the axis and meets a wall at a slant as it does. At a shade each one goes through in
    the shade's colour (its custom colour; by 1 − how solid it is) or comes back off it in its
    colour too, less what a dark colour takes (white plastic gives back 85 %); the plastic's
    roughness spreads both (most of the light a printed wall lets through leaves it scattered all
    round). The socket and the cap take what reaches them. The picture is how much light passes
    through each cell of the section: the path through the cell's ring round the axis per the
    ring's size (the fluence: what a camera sees of the light in a slightly hazy room), one grid
    per how many walls it has met, blurred a little and brought into the screen's range (the
    brightest 1 % white). So it falls off with the distance squared, as light does, with no
    made-up fall-off (`traced in 3D: in the open the light falls off as the distance squared`). It
    works out in a second or two, sharper batch by batch, and again when the parts, their looks,
    the bulb or how far apart they're taken change while it shows. The bar: which light shows
    (**Direct**, after **1**, **2**, **3+** walls) and where it goes: down, sideways (within 60°
    of level), up, and taken (by the walls and the socket), each particle's own way out of the 3D
    lamp. Shown or not and which light are remembered on the device. Not a photometric
    measurement (a wall is its centre line, one albedo for every plastic), but the geometry and
    the fall-off are real. The view's **PNG** keeps the light: its ground and picture are painted
    under the drawing (Safari leaves a picture inside an SVG out when it draws one).
- A setting changed anywhere (the bar, a slider) writes only that setting into the part's line.
- **Shade layers** (12 Nov 2026; the Print group's `shade_layer` and `shade_line`, 0: the pitch
  and the line): the threads print at the pitch and the line, the shades between them at their
  own layer height and line width, for looks. Through the start's fillet the layer and line
  ease along an S-curve of height (`smoothstep`) from the thread's to the shade's, and with a
  straight end back again through the end's fillet, so the end prints at the pitch and other
  shades screw onto it; with no fillet the change is at once, where the straight section ends
  (or starts). A tube is all thread. Overhang compensation works on the local values: a
  layer-height-compensated turn rises `layer × squeeze` and is extruded for the full local
  layer (`vase_revolve`'s `bead_layer` as a field); width compensation widens the local line.
  Along the surface the same, with heights read along the profile. The settings are the
  project's (as the pitch, the line and the flows are), not each shade's: one lamp, one look.
  Ports are unchanged: the threads they fit stay at the line.
- **Closed end** (a shade's tick box, 12 Nov 2026): its end shut by a flat disc (its own layer
  height, the shade's layer by default, and the shade's line) rising through a fillet with its own radius into the wall,
  printed disc down: the disc as a spiral from the middle out, a line a turn, turned so it ends
  exactly on the wall's first point (no step out onto the fillet), then the shade
  as every shade prints (`vase_revolve`, overhang compensation and all), its profile from the
  disc's edge up the fillet (flat at first, so compensated the most) and the body to the
  start's thread, a pitch a turn on the thread; the step from the disc onto the wall is
  printed (`join(link: true)`), no hop. Shown where it threads; its closed end has no ports;
  the disc and its fillet are marks in the Plan.
- **Closed start** (4 Dec 2026, the owner's standing lamp: a tube bulb in the straight section,
  the cable out of the top): `start_closed`, the start's end shut by a flat disc with a hole
  for the cable (`cable_hole`, 0: none). Printed first, on the bed: a spiral from the hole out
  to where the shade's first turn starts (at the seam), a pitch high and a line wide; then the
  shade as it always prints, a pitch up, the step from the disc into the wall printed
  (`join(link: true)`). In the lamp the disc lies past the start's end, over the end of the
  shade it's screwed onto (they touch; the collision check compares beads' middles, half their
  height under the nozzle as printed, so a part shown turned over passes when it only touches).
  Not with a closed end, wide edge down or wings. Ports unchanged.
- **The holder along the first shade's start** (4 Dec, the owner's standing lamp: holder at
  the top of the stem, the bulb hanging down inside it): on the socket, the first shade's
  `along` moves the holder, not the shade: its face goes that far back from where the straight
  start opens out, towards the start's other end (the view: `fixtureOf` takes the shade's own
  `start_out` port for the straight start, exact even with a closed end's disc at the same
  radius). The socket's port carries the holder's thread length as a seventh number (E27 51 mm,
  E14 41 mm, custom `thread_len`), which marks it as the socket itself. Where the thread
  reaches past the start's end, the first shade's `socket_out` port ("Socket, past the start")
  takes another shade at the socket's radius, flush with the thread's end. A project's own
  `port` (outside any component) is also possible now, listed with no part; the Plan offers add
  buttons on such ports too.
- **Prints** (next to Plan, for a project of several parts): every part laid as it prints, each
  on its own bed outline (the printer's bed, its origin where the printer puts it), side by
  side, like a slicer's plates; a card per part: which way up (Flip: its wide edge down, or
  start down; a closed one is "Disc down", always) and its G-code.
- **3D view:** the whole assembly, each shade where it goes; the parts buttons show one shade.
- **Print:** one G-code per shade, each on the bed's centre.

## Phases

All built 8 Nov 2026:
1. Components and parts in the language (parse, expand, rewrites, commands), with tests
   (`crates/lang/src/tests.rs`).
2. `place` and the collision check (`crates/core/src/assembly.rs`, `eval_tests.rs`).
3. The shade component and the Lamp template (`web/templates/lamp.easycad`). A one-shade lamp
   prints EasyGCode's lampshade G-code, all four golden fixtures (`golden_tests.rs`); the
   assembly tests are in `lamp_tests.rs`.
4. The app: settings per part, add and remove, the Plan view (`web/js/parts.js`); the smoke test
   adds a tube on the plan and removes it. 10 Nov 2026: the Plan's add buttons (a `+` and an
   arrow per way, on the face's side), selection and the bar, zoom and pan; the smoke test adds
   shades through the buttons (outside and inside), switches a shape and flips a shade from the
   bar, removes one, selects and deselects, and checks a hidden shade; `settings.test.mjs` checks
   which ports are free and how far along.
5. Docs and the agent's guide.

## Still open

On the roadmap's "Open" list ([roadmap.md](roadmap.md)): the Plan and the lamp's views under
"The app", the shade's own under "Recipes and projects".
