# EasyCAD architecture

*Status (14 Nov 2026): this began as the proposal of 14 Oct 2026 and still reads as one in
places. **What's built:** the three crates of §3 ("Start small"), the web app, the Chat tab's
agent and feature requests, G-code for two printers, the Plan and STEP export; what's open is
in [roadmap.md](roadmap.md), what landed in [devlog.md](devlog.md) and its archives. **Still a
plan, not code:** the ten-crate split and the command registry with undo (§3, §7), incremental
evaluation and caching (§6.4: a run evaluates the whole recipe, a few milliseconds for most
templates), solids beyond a thickened wall's STEP, 3MF, SVG/DXF and Rhino files (§10, §11.1),
handles in the viewport and direct modelling (§9.2, §9.3), the desktop app, MCP and sending to printers (§8.1, §11.3, §12). The
owner's priority is **custom toolpaths and G-code**, lately large pellet prints on the Ginger
G1 ([printers.md](printers.md)); the printing workflow is in
[toolpaths-and-skills.md](toolpaths-and-skills.md), reasoning and sources in
[research.md](research.md).*

---

## 1. The idea in one picture

```
  you ── "describe it" ──▶  agent ── writes / edits ──┐
                                                      ▼
  you ── sliders, handles, small edits ──▶  ┌──────────────────────────────┐
                                            │  definition  (vase.easycad)  │  ← the document
                                            │  parameters + named nodes    │
                                            └──────────────┬───────────────┘
                                                           │ evaluate (Rust engine, incremental)
                                                           ▼
                                   curves · surfaces · solids · toolpaths
                                                           │
                    ┌──────────────┬───────────────┬───────┴────────┬──────────────┐
                 viewport      3MF / STL        G-code         SVG / DXF      .3dm (Rhino)
```

Three rules hold everything together:

1. **The definition is the single source of truth.** It's a small text file that *is* a
   Grasshopper-style graph: parameters at the top, named nodes below. Geometry is never
   stored; it's always regenerated.
2. **Humans and the agent edit the definition through the same commands.** The agent is just
   a fast power user. Every change is a reviewable, undoable step.
3. **Tuning never needs the AI.** Sliders, handles, typing `height 200`, exporting and printing
   are instant, free, offline and deterministic. The AI is for *structure*: creating,
   restructuring, explaining, debugging.

---

## 2. Stack (decided 14 Oct 2026)

| Layer | Choice | Why |
|---|---|---|
| **Engine** | Rust workspace, compiled to **WebAssembly** (browser, phone) and natively (tests, CLI, optional desktop app) | One engine everywhere. Fast, safe, and very agent-friendly (the compiler catches mistakes). Same pattern as ArtCraft. |
| **Geometry** | our own curves and smooth splines (`curvo`, NURBS, was used for smoothing until 6 Nov 2026), `i_overlay` (2D regions/offsets), `kurbo` (2D paths/SVG); later `manifold-rust` (solids), `fidget` (fields) | Pure Rust, permissive licenses, **verified to compile to WASM: 0.44 MB gzipped, ~50 ms for a twisted-vase solve** ([research §4.2](research.md)). |
| **UI** | Plain HTML + CSS + JavaScript ES modules, no framework, **no bundler** (like EasyGCode), **three.js** viewport | Best possible phone experience (native inputs, keyboard, share sheet). Easy to style like EasyGCode. Zero build step for UI code. |
| **The app** | **A web app (PWA)**: the same app in the browser on computer, tablet and phone, installable from the browser, works offline | No installers, no app stores, updates arrive automatically. This is how EasyGCode already works. |
| **Desktop wrapper** | Optional, later: **Tauri 2** around the same `web/` UI | Only for what browsers can't do well: talking to printers on the local network, real file folders. |
| **Agent** | Claude API from inside the app with **your own key** (decided). MCP for Claude Desktop/Code is optional and much later | Standalone: no backend, no account. |

### 2.1 Lessons from browser games (why browser-first is the right call)
Today's browser games use exactly the ingredients this plan uses. Details in
[research §9](research.md#9-lessons-from-browser-games).

| Game technique | What EasyCAD does with it |
|---|---|
| Heavy code compiled to **WebAssembly** | The Rust engine (geometry, toolpaths, G-code) runs as WASM: near-native speed on the phone. |
| **GPU rendering** (WebGL2 → WebGPU) | three.js draws on the GPU. We start with WebGL2 (works on every phone), and the three.js `WebGPURenderer` (with automatic WebGL2 fallback) arrives when we need GPU compute or multi-million-segment toolpaths. |
| **Keep the main thread free** (workers) | The engine runs in a Web Worker; the UI and 3D view never stutter. Only the newest request counts (latest wins), as games drop stale frames. |
| **Multi-threading** (shared memory) | Later: needs "cross-origin isolation" headers. GitHub Pages can't set them (a known service-worker workaround exists); Cloudflare Pages can. |
| **Stream and lazy-load assets** | The core engine loads first (small). Heavy extras (Rhino file support, fonts, big skill libraries) load only when used. |
| **Local storage for big data** (OPFS) | The project library lives on the device (Origin Private File System / IndexedDB), with export/import as files. |
| **Frame budget thinking** | A slider drag must update the preview within ~1–2 frames: coarse preview while dragging, full quality on release. |
| **AI-assisted porting with verification** | The viral browser ports translate old code and check it against the original. We port EasyGCode's math the same way: translate, then golden-test against EasyGCode's own output. |

**Alternatives considered:**
- **Pure Rust UI with egui** (ArtCraft/Halfspace style). Great on desktop, but weak on phones:
  mobile text input, no official iOS target, multitouch not first-class.
- **Dioxus** (Rust compiled to HTML). Young, and UI iterations are slow.
- **Native Swift/Kotlin.** Three codebases.

Because the engine never depends on the UI (§4), the UI could be swapped later without
touching geometry.

---

## 3. Repository layout (target)

```
easycad/
├─ Cargo.toml              Rust workspace (edition 2024)
├─ crates/
│  ├─ lang/    easycad-lang     parser, formatter, syntax tree, error messages (no geometry)
│  ├─ geom/    easycad-geom     value types + thin wrappers over manifold-rust / i_overlay
│  ├─ nodes/   easycad-nodes    the node library: typed inputs/outputs, docs, examples
│  ├─ eval/    easycad-eval     graph building, type checking, incremental evaluation, caching
│  ├─ io/      easycad-io       3MF, STL, OBJ, SVG, DXF writers; importers
│  ├─ print/   easycad-print    toolpaths, bead model, G-code, printer profiles, printability checks
│  ├─ engine/  easycad-engine   session, command registry, history/undo, events
│  ├─ wasm/    easycad-wasm     wasm-bindgen facade used by the web UI (runs in a Web Worker)
│  ├─ cli/     easycad-cli      headless: eval, export, render, mcp
│  └─ mcp/     easycad-mcp      MCP server over the command registry (desktop)
├─ web/                    the app UI: static files, no build step for UI code
│  ├─ index.html  styles.css  manifest.webmanifest  sw.js
│  ├─ js/        app.js  engine.js  viewport.js  params.js  chat.js  chat-text.js  agent.js  print.js
│  ├─ vendor/    three.module.js, anthropic-sdk.mjs, …   (pinned versions, committed)
│  └─ pkg/       generated by CI: easycad_wasm.js + easycad_wasm_bg.wasm
├─ desktop/                Tauri 2 shell (Phase 4)
├─ examples/               vase.easycad, box-with-lid.easycad, attractor-panel.easycad, …
├─ docs/
└─ spikes/                 throwaway experiments with results (none at the moment)
```

**Start small** (this is the layout today): three crates, `lang`, a combined
`core` (= geom + nodes + eval + the print and io parts) and `wasm`, plus `web/`. They get split
once they grow. Inside `lang`: `lexer`, `parser` and `ast`, `expand` (components and parts into
one plain recipe) and `rewrite` (setting values, the printer and parts written back into the
text). Inside `core`: `eval` (runs recipes), `nodes` (the step library), `curve`, `curve_ops`,
`spiral`, `rings`, `legs`, `scatter`, `field`, `surface`, `toolpath`, `toolpath_ops` and `bead`
(geometry and toolpaths), `assembly` (placed parts and their collisions), `deposit` (the bead
simulation) and `wall` (the way up the wall, for the view), `gcode` and `stl` (writers) and
`files` (which file a recipe makes, shared by the app, the CLI and MCP).
`fixtures/easygcode/` holds G-code written by EasyGCode itself for the golden tests
(`scripts/easygcode-fixtures.cjs` regenerates it from a clone of EasyGCode).

---

## 4. Layering rules (enforced by a check script, as ArtCraft does)

```
L0  lang            geom                     ← no UI, no I/O, no JS, compiles to wasm32
L1  nodes  → geom
L2  eval   → lang, nodes        io → geom        print → geom
L3  engine → eval, io, print
L4  wasm, cli, mcp, desktop → engine
UI  web/ talks ONLY to the engine's command API (via wasm in a worker, or Tauri IPC)
```

- Nothing below L4 knows about the browser, Tauri, the file system or the network.
- Everything up to L3 must compile to `wasm32-unknown-unknown` (checked in CI).

---

## 5. The document

### 5.1 The definition file (`.easycad`)
A small, readable, diffable text format. Full draft in
[definition-language.md](definition-language.md). A taste:

```
easycad 0.1
# Twisted star vase

param height    = 160 mm  in 60..300   "Height"
param radius    = 45 mm   in 15..120   "Base radius"
param points    = 7       in 3..16     "Star points"
param twist     = 90 deg  in 0..360    "Twist"
param top_scale = 0.8     in 0.3..1.5  "Top scale"

base     = star(points, outer: radius, inner: radius * 0.82) |> smooth(0.5)
t        = range(0, 1, count: 32)
sections = base |> scale(lerp(1, top_scale, t)) |> rotate(twist * t) |> move(z: height * t)
vase     = loft(sections) |> cap()        # close both ends: a printable solid

show vase
```

- **No loops, no mutation, no file or network access.** Each line is one node and each name
  is a wire. That's why a recipe maps 1:1 onto a graph of components (the Graph tab drew it
  that way until 1 Nov 2026), and why AI-written definitions are safe to run.
- **Lists replicate automatically** (Grasshopper/Dynamo style). `t` is a list of 32 numbers, so
  `sections` becomes a list of 32 curves without any loop.

### 5.2 Value types
`Number` (with a unit dimension: length, angle, ratio, count), `Bool`, `Text`, `Domain`
(`a..b`), `Point`, `Vector`, `Plane`, `Curve` (NURBS or polyline, 2D or 3D), `Region`
(planar areas with holes), `Surface`, `Solid` (watertight mesh), `Mesh` (display/reference),
`Toolpath`, `Printer`, `Record` (multi-output nodes, e.g. `bbox(x).max.z`), `List`, and
`Field` (since 1b): a number that varies over space, such as the distance to a curve. Arithmetic
on fields builds a small expression tree that steps evaluate at each point they make.

### 5.3 Units and tolerances
- Internally everything is **mm** and **degrees**. Literals take units (`5 cm`, `2 in`,
  `90 deg`, `15 %`).
- **Document tolerances** (like Rhino's): model tolerance (default 0.001 mm), plus *preview*
  and *export* tessellation quality. The spike showed tessellation tolerance can swing cost by
  100×.
- **Fit tolerances are ordinary parameters** (`clearance`, `hole_compensation`), visible and
  tunable. The agent is told to create them instead of baking numbers in.
- **Printer profile** (nozzle, line width, layer height, bed size, XY compensation, max
  overhang) is a value that definitions can read, so parts adapt to the printer.

### 5.4 Lists (the Grasshopper part)
- Each node input is *item* or *list* access.
- An item input that receives a list makes the node run per item. With several lists, the
  **longest list** rule applies (Grasshopper's default).
- `cross(a, b)` gives every combination; `flatten`, `zip` and `shift` cover the common
  data-tree needs (`flatten` and `shift` exist since 1c).
- A list of lists works like a tree's branches: a list input runs once per inner list
  (`count([[1, 2], [3]])` is `[2, 1]`).
- Full Grasshopper data trees with paths are deliberately **not** in v0. Nested lists cover
  most cases; revisit later.

---

## 6. Evaluation engine

1. **Parse** to a syntax tree, keeping comments and formatting. A canonical formatter means
   agent output and human edits always look the same.
2. **Resolve** names into a DAG (directed acyclic graph). Cycles and unknown names are errors
   with line numbers and suggestions ("did you mean `radius`?").
3. **Type check** against node signatures. Mistakes become readable errors, not crashes.
4. **Evaluate in topological order with caching.** Each node's result is keyed by its own text
   plus its inputs' hashes. Moving one slider re-runs only the nodes downstream of it
   (Grasshopper's "expire" model).
5. **Two quality levels.** *Preview* while dragging (coarse tessellation), *final* on release
   and export.
6. **Never block the UI.** The engine runs in a Web Worker (browser) or a thread pool
   (desktop). Meshes cross over as typed arrays.
7. **Errors stay local.** A failing node turns red with a message; independent branches still
   evaluate (like Grasshopper's orange/red components).
8. **Determinism and limits.** Same text + same parameters gives the same output (randomness
   is always seeded). Hard limits on list sizes, triangle counts and time turn a runaway
   definition into an error instead of a frozen phone.

---

## 7. Commands: one API for UI, agent, CLI and MCP

Borrowed directly from ArtCraft: **every action is a command** with a stable id, a JSON
parameter schema, docs and an undo record. The UI, the in-app agent, the CLI and the MCP
server all call the same registry.

| Area | Commands (initial) |
|---|---|
| Document | `doc.new`, `doc.open`, `doc.save`, `doc.export {format}` |
| Definition | `def.get`, `def.apply_edits {edits}`, `def.replace {text}`, `def.format` |
| Parameters | `param.set {name, value}`, `param.lock {name}`, `param.reset {name}` |
| Printer | `setPrinter`: `easycad_lang::set_printer`, a text edit of the `printer` line, parsed again before it's used (the graph commands it came from were removed with the Graph tab, 1 Nov) |
| Evaluation | `eval.run`, `eval.inspect {node}`, `eval.diagnostics` |
| View | `view.render {views, size}` (provided by the UI, returns PNGs) |
| Print | `print.check`, `print.toolpath`, `print.gcode {printer}`, `print.send {printer}` (desktop) |
| History | `history.undo`, `history.redo`, `history.snapshot {name}`, `history.list` |

**Undo** is a snapshot of (definition text, parameter values). Documents are tiny, so history
is cheap and can be kept forever. That also enables *variants* ("save as variant B").

---

## 8. The agent

### 8.1 Where it runs
*Decided 14 Oct 2026 (in the app, your own key); built 15 Oct 2026 as the **Chat** tab
(`web/js/chat.js`, `web/js/agent.js`). Setup: [api-key.md](api-key.md). Agent "skills":
[toolpaths-and-skills.md](toolpaths-and-skills.md#skills-how-the-agent-learns-your-ways).*

1. **In the app** (phone, web, desktop): the Chat tab runs the agent loop in the browser and its
   tools run locally on the engine. Claude is reached one of two ways:
   - **password → your own proxy** (`agent-proxy/`, a Cloudflare Worker deployed by CI from
     GitHub secrets): the proxy holds the API key and checks the password, so a device only
     knows the password;
   - **key on this device**: the official SDK calls the Claude API directly
     (`dangerouslyAllowBrowser: true`), acceptable because it's your key on your device.

   The official TypeScript SDK is vendored as one pinned ES module
   (`web/vendor/anthropic/`) and loaded only when the chat is used.
2. **Through MCP: the EasyCAD connector** (built 10 Dec 2026, [agents.md](agents.md)):
   - the app's commands are `window.easycad` (`web/js/api.js`): what the Chat tab's tools do,
     plus opening and saving project files, exports, looks, rendering to the end and variants
     side by side, each one call;
   - the connector (`web/connector/easycad-mcp.mjs`, no dependencies) opens the live app in a
     headless Chrome or Edge on the user's computer and offers those commands to **Claude
     Desktop / Claude Code** as MCP tools, reading and writing files on disk. Your Claude plan,
     not API billing; renders on the computer's graphics card;
   - it's installed once as a desktop extension (`easycad.mcpb`), whose launcher fetches the
     newest connector from the site at each start: every deploy updates it.
3. **Later, a connector on claude.ai** (a remote MCP server), for a phone with no computer on:
   recipes, settings and G-code, but no path-traced renders (no graphics card there).
4. **Later, WebMCP**, once browsers ship it unflagged: the PWA registers its commands as
   browser-agent tools (`window.easycad` is most of the way there).

### 8.2 Model
- **Default: Claude Sonnet 5.5 at `medium` effort** (decided 15 Oct 2026, the owner's choice for
  cost): adaptive thinking with summarized thinking shown in the chat. Opus 5.5 (hard new
  inventions) and Haiku 5.5 (quick edits) are one setting away, as is effort (low/medium/high).
- Forced tool choice isn't available on these models, so tools use `tool_choice: auto` and the
  app validates every tool input itself (inputs stream in as they're written).
- Server-side refusal fallback (`fallbacks: "default"`) is on for Sonnet and Opus.

### 8.3 Tools (in the browser; each change runs the recipe and reports back)

| Tool | Purpose |
|---|---|
| `edit_recipe` | Exact find/replace edits, all or none; the recipe runs and the result comes back |
| `write_recipe` | A whole new recipe (new projects, rewrites) |
| `set_settings` | Move sliders (values clamped to their ranges) |
| `set_printer` | Switch printers (the recipe's `printer` line follows), apply a material preset (the Ginger G1's, from Ginger Slicer) and change the printer's settings by the Print tab's keys (checked and clamped like its fields, to the machine's own ranges, saved on the device) |
| `look` | One picture, four views: perspective, plus front, side and top as orthographic views. The agent's eyes |
| `read_recipe` | The current recipe with line numbers |
| `request_feature` | When no combination of steps can do what the user wants: a precise, general proposal for the missing step, filed as a GitHub issue. Claude Code builds it, and the chat carries on when it's live (§8.8) |

Every result is compact text: problems by line, each step and what it made, the settings, the
drawn size, and print numbers (layers, height, volume, time, flow, overhang). Each message also
carries the project as it is now (recipe with line numbers, last run, and the printers with every
setting of the chosen one: key, value, unit).
Later: `check_print` (thin walls, bed fit), `ask_user` with quick replies, locked parameters.

### 8.4 The loop
```
understand the request
  └─ critical dimension missing or conflicting?  → ask_user   (or guess AND mark it @assumed)
write / edit the definition  →  evaluate  →  fix errors (one at a time)
render 3–4 views  →  compare against the request  →  one targeted fix per round
finish: what changed · which parameters to play with · what was assumed
```
This follows the 2026 research: ask before inventing (ProCAD), check every step, use a visual
critic, small diffs (Procedura).

### 8.5 The system prompt (cached)
1. Role and collaboration rules (below).
2. **Language guide (`web/js/language-guide.js`, shared with "Copy for AI") + node catalog
   generated from the node registry**, so it can never drift from the code. About 4–8k tokens,
   byte-identical on every request so it stays cached (cache reads cost a tenth).
3. Your own standing rules ("Your rules" in AI settings).
4. Per message, not in the system prompt (so the cache holds): the recipe, its last run, the
   printer and bed.

**Memory:** the project's memory is the recipe itself plus its `note` lines, which the agent
keeps current and which travel with the file. The chat is kept on the device (IndexedDB) until
"New chat"; the conversation is append-only, which keeps the cache and Claude's own reasoning
valid between requests.

### 8.6 Collaboration rules (enforced by the engine where possible)
- Expose every meaningful dimension as a `param` with a sensible range, a label and a group.
  Tolerances are always explicit parameters.
- **Locked parameters can't be changed by the agent.** The engine rejects the edit and says why.
- Minimal diffs; never silently rewrite your manual changes; whole-file rewrites only for
  brand-new designs.
- Guesses are visible: `param clearance = 0.3 mm in 0..1 "Lid clearance" @assumed`.
- **The chat box is also a command line.** `height 200`, `twist +15`, `export 3mf`, `undo`,
  `print` are handled locally, instantly and for free. Only real requests go to the AI.

### 8.7 Cost and privacy
- Tuning, exporting and printing cost nothing.
- **Rough estimate:** with Sonnet 5.5 a small change costs about $0.01–0.05 and a new project
  about $0.05–0.25, depending on how many run-look-fix rounds it takes; Opus 5.5 about twice
  that. The chat shows each answer's cost (details in [api-key.md](api-key.md)).
- What gets sent: your message, the definition text, parameter values and rendered images.
  No files, no keys, nothing else.

### 8.8 Feature requests: the steps grow themselves (since 17 Oct 2026)

When the steps can't do something, the agent files a feature request instead of faking it. A
Claude Code session in GitHub Actions builds the step, and the workflow, not the AI, checks it,
merges it, deploys it and comments on the issue. Then the app picks the conversation up again.
How, with the safety rules and setup: [feature-requests.md](feature-requests.md).

```
agent: request_feature ──► proxy /feature-request ──► GitHub issue (label feature-request)
                                                            │
                     .github/workflows/feature-builder.yml ◄┘
                       build: Claude Code (PROMPT.md) → branch, or an answer, or "stuck"
                       ship:  CI on the branch → guard.sh → merge → CI + deploy → comment
                              (failure: revert, try again; three attempts, then a person)
                                                            │
app: checks the issue (public API) ◄────────────────────────┘
     shipped → reload for the new engine → "(EasyCAD: … is built and live)" → agent carries on
```

---

## 9. User interface

### 9.1 Layouts

**Phone (portrait):**
```
┌──────────────────────────────┐
│ EasyCAD   Twisted vase  ↶ ↷ ⋯│
├──────────────────────────────┤
│                              │
│         3D viewport          │  drag = orbit, pinch = zoom, two fingers = pan;
│                              │  3D / Front / Side / Top, Parallel (default) or perspective
│                              │  Line width: the toolpath as solid beads at their real size
│                              │  (a round bead swept along the path, round at corners and ends)
│                              │  Simulate: the beads as the plastic would lie (a heightfield of
│                              │  what's printed; a smaller gap under the nozzle, a wider bead)
│                              │  Nozzle: upright, tilted up to 45° or along the wall (the
│                              │  nozzle and the beads stand along it; preview only)
│                              │  Colour by Custom: a colour and opacity per part, and the
│                              │  light's highlights and shadows (simple renders)
│                              │  Plan (recipes with parts): the parts cut through their
│                              │  axis; tap a part for its bar, a + and arrow to add one
│                              │  Colour by: height, speed, flow, line width or layer height,
│                              │  with a legend; a progress slider scrubs through the print,
│                              │  a nozzle where it's got to (drag, or scroll over it)
├──────────────────────────────┤
│ [Settings] [Chat] [Recipe] [Print]
│  Shape                       │
│  Height      ━━━━●━━━ 160 mm 🔒│
│  Twist       ━━●━━━━━  90°   │
│  …                           │
├──────────────────────────────┤
│ 💬 Describe a change… or "height 200" │
└──────────────────────────────┘
```

**Desktop (≥ 960 px):** viewport left (large), its controls in a strip under it. The right column
holds the tabs Settings / Chat / Recipe / Print / About.

**The page never scrolls** (an app shell that fills the screen): the panels scroll on their
own under their pinned tab row, so the viewport stays in sight however long the settings are.
On a phone (up to 700 px wide) the 3D view itself takes 38 % of the screen's height and its
controls tighten up under it (one row that slides sideways, the print progress, the legend and
stats, the colour sliders side by side), so the view and its controls fill about the top half
and the panels scroll in the rest, down to the screen's bottom edge; the header is smaller. A
grip under the view sizes it (dragged, from 110 px to 70 % of the screen, kept on the device;
a double tap switches between a fifth of the screen and the size it had, `view-size.js`); under
200 px the view keeps only its row of buttons. The page is pinned to the screen's edges
(`position: fixed`): on an iPhone's home-screen app `100dvh` came out a status bar short. Elsewhere the viewport
takes the top 52 % (at least 260 px). Nothing sits on the 3D view.

### 9.2 Panels
- **Viewport** (three.js):
  - shaded + edges, curves as fat lines, toolpaths coloured by speed (as in EasyGCode);
  - a project with several parts gets a toggle per part, like layers: each shows or hides its
    toolpath and the shown shapes only it is made from (the engine tells which those are);
  - section plane, measure tool, x-ray;
  - **handles**: point parameters show as draggable dots, and transforms show a gizmo.
    Dragging writes parameter values, no AI involved.
  - a recipe with a `socket` setting shows the lamp's fittings (holder, bulb, cable) in the 3D
    view and the Plan; the **Render** view path traces the lamp, light on or off, into a PNG
    with a transparent background ([rendering.md](rendering.md)). A view: it reads the result
    and the custom colours, and edits nothing.
  - **a lost GPU context:** a phone's browser can take the 3D view's WebGL context away (short
    of memory, or in the background) and not give it back. When none comes back within about a
    second, the view frees the Render view's path tracer (the other big user of the GPU; while
    the Render view is open, when it closes) and rebuilds itself on a fresh canvas
    (`viewport.listen` keeps the app's listeners on it). Three losses in a minute: an error asks
    to reload.
- **Params:** auto-generated from `param` lines:
  - sliders, number fields, toggles and dropdowns, in fold-out groups (one per `group`);
  - lock icons, and "assumed" badges with a one-tap "OK, keep it".
- **Graph** (15 Oct, removed 1 Nov 2026 to streamline the app): the definition drawn as components and wires,
  like Grasshopper:
  - settings are sliders on the left; each step is a component with its pipe stages listed
    inside; every name an input reads is a wire; `print` and `export` are sinks on the right;
  - components are coloured by status and show what they made;
  - the selected one is drawn in the highlight colour in the 3D view;
  - you can drag wires from outputs to inputs, add components from a searchable palette
    (double-click, or drop a wire on empty space), and type inputs in the inspector below;
  - preview, rename, remove, add sliders and change their ranges, undo;
  - every edit is a graph command, so a text edit (§7); positions you drag to are kept on
    the device (a `layout` block in the file is still a plan, §4 of the language doc).
- **Code:** the `.easycad` text with highlighting and inline errors (a simple editor first,
  CodeMirror later).
- **Print:** printer, material, estimates (time, length, weight), checks, export buttons, send
  to printer (desktop).
- **Chat:** conversation, the change summary for each agent turn with **Accept / Undo**, and
  quick-reply chips for questions.

### 9.3 Direct modelling without AI (the "simple tasks" part)
- Tap or click to place points, giving a `polyline`/`interpolate` node whose points are an
  editable list parameter. This is the equivalent of Grasshopper's "set multiple points"
  (internalised data).
- Drag handles and use gizmos (as above).
- "Bake" a result into a fixed shape to stop it changing; "un-bake" by undo.

### 9.4 Look
- **Same design tokens as EasyGCode** for the dark theme: `--bg #0f1115`, `--card #181b22`,
  `--card2 #1f232c`, `--text #e7eaf0`, `--muted #9aa3b2`, `--accent #4f9dff`,
  `--accent2 #2bd9a0`, `--warn #ffb454`, `--border #2a2f3a`.
- Plus a matching light theme for daylight use, following the system setting.
- System font, rounded cards, a scrollable tab row, safe-area insets.

---

## 10. Files and interop

**Project files** (decided 14 Oct 2026):
- One project is one `.easycad` file with project info, settings, the recipe, optional presets
  and the optional agent conversation.
- Opening it brings back the same settings window. Details in
  [toolpaths-and-skills.md](toolpaths-and-skills.md#project-files-save-and-reopen-exactly-where-you-were).
- Projects live in an on-device library (OPFS/IndexedDB) and can be exported/imported as
  files.

| Format | Direction | Notes |
|---|---|---|
| `.easycad` | open/save | The project (text, diffable, git-friendly). A trailing optional `layout` block stores graph-node positions. |
| **G-code** | export/send | **The main output** (§11): custom toolpaths for the Bambu P1P and the Ginger Additive G1 (`docs/printers.md`). |
| Settings presets (`.json`) | export/import | Values and printer settings, no recipe, like EasyGCode's "Save settings". |
| **STL** | export | Since 1b: `export shape as "x.stl"` (binary STL of surfaces and solids). |
| 3MF, OBJ, GLB | export | Later, only when needed. |
| SVG, DXF | export/import | 2D curves for laser cutting, plotting, references. |
| **`.3dm` (Rhino)** | export/import | Via **rhino3dm.js** (MIT), loaded only when used. Curves and NURBS surfaces export as real NURBS; meshes as meshes. Import brings curves in as reference parameters. |
| STL/3MF | import | As reference meshes or boolean inputs (manifold-rust's robust engine repairs messy meshes). |
| **STEP** | export | Since 12 Nov 2026: `export shape as "x.step"` (AP214, `crates/core/src/step.rs`, no dependency). Shapes of revolution as exact faces (planes, cylinders, cones bounded by circles), anything else as flat triangles; solids as `MANIFOLD_SOLID_BREP`. General B-rep (B-spline lofts, booleans) still needs a kernel (`truck`, or OpenCascade on desktop). |

---

## 11. 3D printing

**Decided 14 Oct 2026: custom toolpaths come first** (§11.2, and the full workflow in
[toolpaths-and-skills.md](toolpaths-and-skills.md)). No slicing logic, no slicer round-trips.
The solid path below stays as a later option.

### 11.1 Solid path (later)
Definition → watertight solid → **printability checks**:
- overhang map against the printer's max angle;
- walls thinner than two line widths;
- bed fit;
- open edges.

Then **3MF** to Bambu Studio / OrcaSlicer / PrusaSlicer. On desktop, optionally slice headless
with **OrcaSlicer's CLI** and send.

### 11.2 Toolpath path (EasyGCode inside EasyCAD)
Curves are toolpaths:
- `vase_spiral`, `toolpath(curve, width, height)`, patterns (waves, spikes),
  fillets/overhang compensation, brims;
- the volumetric bead model `beadArea(w,h) = (w−h)·h + π·(h/2)²`;
- pellet (Klipper) and filament (Marlin/Bambu) modes.

The preview colours toolpaths by feed, exactly as EasyGCode does.

**Migration plan for EasyGCode's engine:**
1. Port the shared core (bead model, G-code writer, start/end blocks, vase spiral, brim).
   *Done in 1b except the brim (`core::gcode`, `core::toolpath`, `core::bead`).*
2. **Golden tests:** for the same settings, EasyCAD's G-code must match EasyGCode's command for
   command (comments aside), against G-code written by EasyGCode itself (`fixtures/easygcode/`,
   regenerated by `scripts/easygcode-fixtures.cjs`). *Done in 1b for the spiral disc (three
   cases) and the vase spiral (EasyGCode's lampshade set up as a cylinder): every command
   identical.*
3. Re-express each EasyGCode project (vessel, lampshade, thread, container, spiral disc, coat
   hanger, …) as an `.easycad` template **made of general steps**, not a dedicated generator
   per project. A step is added to the engine only when no combination of existing steps can
   do the job, and then it's written to be reused (the spiral disc needed `spiral`,
   `interlock` and fields; none of them is disc-specific). After that the agent can make new
   ones ("a lampshade for E27 with a wavy rim").
4. EasyGCode keeps working as-is the whole time. Nothing is taken away.

**Safety:** before writing G-code the engine checks that every point is on the bed and below
the build height (from the printer settings), and every extrusion amount sane; the end lift
stops at the build height. A failing toolpath gets a message instead of a file.

### 11.3 Sending to printers
- **Klipper/Moonraker:** from the desktop app (reliable). From the web app it only works if
  the browser allows local-network requests and Moonraker's `cors_domains` lists the app.
  Chrome yes (with a permission prompt); iPhone Safari probably not.
- **Bambu:** LAN + Developer Mode only, desktop app, later.
- **Always works:** download / iOS share sheet, as EasyGCode does now.

---

## 12. Distribution

| Target | How |
|---|---|
| **Web / phone** (the app) | GitHub Actions builds the WASM, then deploys `web/` to GitHub Pages from the default branch. Installable PWA, works offline. **The repo is public** (since 15 Oct 2026), so Pages is free; it needs Settings → Pages → Source: GitHub Actions once. Going private later needs GitHub Pro (then set the `DEPLOY_PAGES` variable). Cloudflare Pages remains the option for the headers multi-threading needs. |
| **Desktop** | Tauri 2 builds macOS (`.dmg`), Windows (`.msi`/`.exe`) and Linux (AppImage/`.deb`) installers on GitHub Releases. A few MB each. Code signing (Apple Developer account for macOS notarisation; optional Windows signing) avoids "unknown developer" warnings. |
| **App Store / Play Store** | Optional, later, via Tauri 2 mobile from the same code. Needs Xcode on a Mac and an Apple Developer account to build and sign, but no Swift code. The PWA covers the phone until then. |

---

## 13. Engineering rules

- **Never crash.** No `unwrap`/`expect`/`panic` in non-test Rust (clippy deny list), no
  `unsafe`. A bad definition, file or parameter gives an error message, never a crash.
- **Never break WASM.** CI builds `wasm32` on every change. **Size budget:** ≤ 3 MB gzipped
  for the engine to start with (the spike is at 0.44 MB).
- **Performance budget:** a parameter change gives a preview in under 100 ms on a mid-range
  phone for the example definitions.
- **Tests with every change:**
  - unit tests;
  - golden tests (definition → mesh volume/bounds/hash; settings → G-code text);
  - parser round-trip and fuzz tests;
  - a Playwright smoke test of the UI, run by hand before UI changes (not in CI since 1 Nov 2026).
- **Agent-ready repo** (from ArtCraft): `CLAUDE.md` first, then docs, then a short dev log so
  every new session can pick up where the last one stopped.
- **Small, boring dependencies.** Pinned, permissive licenses only (MIT/Apache/BSD/0BSD;
  MPL-2.0 acceptable; no GPL/AGPL in the shipped app).
  - EasyCAD itself is **all rights reserved** (decided 14 Oct 2026; the repo is public since
    15 Oct, which doesn't make it open source). Permissive licenses
    allow that.
  - Their notices are listed in `THIRD-PARTY-NOTICES.md` and shipped with the app.

---

## 14. Risks and how we handle them

| Risk | Mitigation |
|---|---|
| The language design is the biggest decision | Keep v0 tiny. Version header in every file (`easycad 0.1`). Canonical formatter. Automatic migration when the syntax changes. |
| `manifold-rust` is 0.x / new | Wrap them behind our own `geom` API, cover with golden tests, pin versions. Fallback for booleans: the C++ Manifold via its official WASM package. |
| Mesh-only solids can't do true edge fillets, or exact STEP faces for lofts, yet | Fillet in the profiles (curve fillets) and round with distance fields for now. Exact B-rep is a later milestone (Phase 7). |
| iOS can evict PWA storage | Explicit save/share of `.easycad` files, autosave plus "export backup", the desktop app. |
| AI quality varies | AI is optional; locks, diffs, undo; a small eval set of real prompts run on every prompt change. |
| Scope creep ("rocket ship") | The roadmap phases each end with something usable on the phone. Nothing starts before the previous phase is useful. |
