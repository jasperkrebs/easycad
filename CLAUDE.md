# CLAUDE.md: working on EasyCAD

Guidance for Claude Code (and humans) working in this repo. Read this first.

## What this is

EasyCAD is "EasyGCode without fixed tabs": a lightweight, agent-first parametric modeller for
**custom 3D-printing toolpaths**.
- An agent (or the user) writes a small dataflow project (`*.easycad`, a Grasshopper definition
  as text).
- The user tunes it in the project's settings window.
- The Rust engine turns shapes into curves, curves into toolpaths, and toolpaths into G-code
  (Bambu P1P filament; the Ginger Additive G1, a Klipper pellet printer, `docs/printers.md`).

**Where we are (14 Nov 2026):** live and in daily use, deployed from `main` to GitHub Pages
(public repo, all rights reserved). Work follows the owner's prints, not a phase plan: what's
open, split between the two agents, is on the roadmap (`docs/roadmap.md`, "Open"). Priorities:
- custom toolpaths and G-code that print well on the owner's printers;
- project files that reopen with their settings window;
- the agent with the user's own API key.

## Read in this order

1. `README.md`: the idea
   - `docs/working-together.md`: the two agents, their branches, who owns what
2. `docs/roadmap.md`: what it does today, the decisions that stand, what's open (by owner)
3. `docs/toolpaths-and-skills.md`: the core workflow (shapes → curves → toolpaths → G-code,
   skills, project files)
4. `docs/architecture.md`: how it's built and why
5. `docs/definition-language.md`: the project file / recipe language (§2: what works today)
   - `docs/easygcode-coverage.md`: which steps build each EasyGCode project, and what's missing
   - `docs/printers.md`: the printers (the Ginger G1 from its wiki), their limits and checks
6. `docs/devlog.md`: what landed recently (older months in its archives)
7. `docs/research.md`: background and sources, when you need the "why"

## Build and run

```sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
scripts/build-web.sh               # wasm32 build + wasm-bindgen → web/pkg/ (fails over the size budget)
scripts/serve.sh                   # serves web/ at http://localhost:8080 (WASM can't load from file://)
node scripts/smoke-test.cjs [dir]  # headless Chromium, phone + desktop; screenshots into [dir]
node scripts/agent-test.cjs [dir]  # the Chat tab against a scripted stand-in for the AI
node scripts/request-test.cjs [dir]  # feature requests: filed, shipped, the chat carries on
node scripts/render-test.cjs [dir]   # the Render view: fittings, a path-traced render (slow on a software GPU)
node --test agent-proxy/worker.test.mjs scripts/requests.test.mjs scripts/print.test.mjs scripts/settings.test.mjs scripts/sketcher.test.mjs scripts/petal.test.mjs scripts/coil.test.mjs scripts/glass.test.mjs scripts/fruit-bowl.test.mjs scripts/fixture.test.mjs scripts/light.test.mjs scripts/connector.test.mjs cloud-connector/server.test.mjs cloud-connector/node.test.mjs scripts/template-changes.test.mjs   # the AI proxy, feature requests, printers, list settings, the sketcher's files, the Petal's editors, the Coil's physics, the glass's editor, the Fruit bowl's, the lamp's fittings, the plan's light and the agents' connectors (desktop and claude.ai)
node --test scripts/prints.test.mjs   # the owner's approved prints still make their G-code (needs scripts/build-web.sh)
python3 scripts/hand-checked-fixtures.py --check   # hand-checked G-code fixtures up to date
FUZZ_CASES=5000 cargo test --release -p easycad-core --test fuzz   # a long round of damaged recipes (40 run with every `cargo test`)
cargo test --release -p easycad-core --test sweep -- --ignored --nocapture   # every setting at its ends, with timings
python3 scripts/third-party-notices.py   # after adding/updating a dependency (CI runs --check)
```

CI (`.github/workflows/ci.yml`) is kept light: on pull requests and `main` it runs the Rust
checks and tests (the G-code checks and the quick open-and-print of every template included),
the notices and fixture checks, the node tests, the approved prints and the web build; a pull
request that changes the app (`web/`, but not only `web/templates/`) also runs the smoke test
(its screenshots are the run's artifact). The agent and request tests are not in CI: run them
yourself before a UI change, and look at the smoke-test screenshots.

**Which checks a change needs** (keep it quick: the full set only for app changes):
- **A recipe or template** (`web/templates/`, `fixtures/recipes/`, recipe docs; tests read frozen
  copies in `fixtures/templates/`, update the copy when a recipe change should be tested, `docs/templates.md`): `cargo test
  --workspace` (it opens and prints every template, `templates_tests.rs`, in seconds). No smoke
  test, no web build.
- **The engine or the language** (`crates/`): the Rust checks and tests, then
  `scripts/build-web.sh` and the approved prints.
- **The app** (`web/js`, `index.html`, `styles.css`): the node tests and the smoke test; the agent,
  request and render tests when the change touches them.

- `web/pkg/` is generated; never edit it or commit it.
- `wasm-bindgen-cli` must match the `wasm-bindgen` version in `Cargo.lock` exactly.

## Non-negotiables

- **The definition is the single source of truth.** Geometry is always regenerated from the
  `.easycad` text plus parameter values. Slider moves, printer choices and agent edits all
  become edits to that text (through `easycad_lang`'s rewrites, which touch only their own
  piece of the text and are parsed again before use).
- **Everything is a command.** UI, in-app agent, CLI and MCP go through one command registry.
  No feature exists only in the UI.
- **Layering.** Engine crates never depend on UI, browser, Tauri, file system or network code
  (see the layer table in `docs/architecture.md` §4). The UI talks only to the command API.
- **Never crash.** No `unwrap`/`expect`/`panic!`/`todo!` in non-test Rust, no `unsafe`. Bad
  input of any kind becomes an error message. Every crash fix comes with a regression test.
- **Never break wasm.** Everything up to the engine must build for `wasm32-unknown-unknown`,
  and stay inside the size budget.
- **Tuning never needs the AI.** Parameter changes, exports and printing are local,
  deterministic and instant. The AI is optional.
- **No explanations inside the app.** The UI shows settings, results, warnings and errors;
  how things work goes in the README and `docs/`, not in paragraphs on screen.
- **Phone-first UI in the EasyGCode style** (see `docs/architecture.md` §9.4 for the tokens).
  Plain HTML/CSS/ES modules, no framework, no bundler. Third-party UI code is vendored and
  pinned in `web/vendor/`.
- **Licenses.** EasyCAD is all rights reserved: the repo is public, but not open source.
  Dependencies must be permissive (MIT/Apache/BSD/0BSD; MPL-2.0 OK). No GPL/AGPL in the shipped
  app. Add every new runtime dependency (Rust crate or vendored JS) to `THIRD-PARTY-NOTICES.md`
  in the same change.
- **G-code safety.** G-code drives real machines. Three checks guard it:
  - **The basics, against EasyGCode:** the start and end blocks (kept identical to EasyGCode's
    proven ones), the extrusion and flow arithmetic and the vase spirals stay golden-tested
    against EasyGCode's G-code (`fixtures/easygcode/`, made by EasyGCode itself with
    `scripts/easygcode-fixtures.cjs`; EasyGCode is never changed). These tests set EasyGCode's
    settings themselves: templates and new features don't have to match EasyGCode.
  - **The owner's approved prints** (`fixtures/prints/`): a project file saved from EasyCAD
    (with its printer settings) and the G-code that printed well. The engine must keep making
    exactly that G-code (`scripts/prints.test.mjs`). Changing one (`UPDATE_PRINTS=1`) only
    with the owner's OK, said in the pull request. Add one when the owner says a print worked.
  - **New steps** need no EasyGCode match and no hand-checked fixture: test what their
    G-code does (heights, widths, extrusion per mm) in Rust. Hand-checked fixtures
    (`fixtures/hand-checked/`, `scripts/hand-checked-fixtures.py`) stay as they are and are
    optional for new work.
- **Speeds as volumetric flow.** Templates and the agent set `flow:` (mm³/s), not `speed:`.
- **General steps, not per-project code.** A new project is a recipe. Add an engine step only
  when no combination of existing steps can do the job, and make it reusable (see
  `docs/creating-shapes.md`).

## Conventions (once code exists)

- **Rust:** edition 2024, `cargo fmt`, `cargo clippy -- -D warnings`, tests with every change.
  Golden tests for geometry (volume/bounds/hash) and G-code (exact text).
- **JavaScript:** ES modules, 2-space indent, small pure helpers, JSDoc types. Comments explain
  geometry and intent, as in EasyGCode.
- **Docs move with the code.** When behaviour changes, update the relevant doc in the same
  change. Add a short entry to the dev log (what landed, what's still open).
- `spikes/` are throwaway experiments with written results. Never import them from the app.

## Feature requests (unattended builds)

The in-app agent files a GitHub issue labelled `feature-request` when no combination of steps
can do what the user asked. The Feature builder workflow runs Claude Code on it, unattended
(`docs/feature-requests.md`). If that's you:
- `.github/feature-builder/PROMPT.md` is your brief;
- the workflow, not you, pushes, merges and deploys;
- it refuses a merge that touches `.github/`, `agent-proxy/`, EasyGCode's fixtures,
  `CLAUDE.md`, dependencies or `web/vendor/`, or that removes tests;
- a change to `crates/core/src/gcode.rs` waits for the owner's review.

## Collaboration workflow

Two agents work on EasyCAD, each on its own long-lived branch, each with its own kind of work
(`docs/working-together.md` has who owns which files):
- **`general-manager`**: the app and its architecture: engine, language, app UI, G-code safety,
  build, CI, docs on how it all fits. General changes, never one project's.
- **`recipe-developer`**: recipes and projects: templates, the owner's project files, tuning
  and test prints. Needs a step the app doesn't have? It writes down what's needed ("Needs from
  the app" in its pull request and the dev log) and the general manager builds it.

Know which one you are from your branch, and stay in your area: ask, don't edit, the other's.

Every task, on either branch:
- `main` is the live app (every push deploys to GitHub Pages) and moves while you work.
  **Before starting, `git fetch origin` and `git merge origin/main`**; again before opening a pull
  request. Merge, never rebase or force-push.
- **Every change ends in a pull request, without asking.** Work on your branch; once the change is
  done and its checks pass, commit, push and open a pull request into `main` (the owner's standing
  request). If your branch already has one open, push to it and update its description instead.
  The owner merges it, never you. Keep pull requests small, one topic each. (Unattended feature
  builds: the workflow opens it, see above.)
- Resolve conflicts by keeping both sides' changes; in the other agent's files take theirs and
  re-apply only what yours needs. Run the checks after.
- Dev log entries end with the branch: `## 2026-11-14: … (general-manager)`.
