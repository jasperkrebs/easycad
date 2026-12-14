# Agents: EasyCAD from Claude, outside the app

The Chat tab is EasyCAD's agent inside the app. This is the same, outside it: Claude (the desktop
app, also from your phone through it, or Claude Code) opens your project files, changes them,
renders them and writes G-code, through the **EasyCAD connector**. No clicking through tabs, no
screenshots of the app, no file dialogs or Downloads folder.

## Why (8 Dec 2026)

A render session driven through a browser by hand showed what an agent needs:

| What went wrong | What's here now |
|---|---|
| It couldn't use the file picker, so it rebuilt the project from a template by hand | `open_project` reads the file from disk |
| A render stalled at 0–5 samples whenever its pane or tab was out of sight (about three hours) | the connector's browser is headless and never slowed down; the app's render no longer waits for the screen's frames when the page is hidden (`later` in `render.js`) |
| Progress checked by screenshots and 30-minute timers | `render` returns when done, or reports progress; its files are written when it's done anyway |
| The PNG went to Downloads, or stuck as a temporary file | the pictures are written where asked, next to the project |
| Colours, bulb and camera changed "only in the app": no file could make that render again | every render writes the `.easycad` it was made from; `save_project` keeps variants |
| The camera set by eye, the picture's shape following the window (2500×714, ×1685, ×2004) | `azimuth`, `elevation`, `zoom` in degrees; `aspect` and `size` given |
| Concepts by clicking (a missed button, a timed-out batch, broken previews not noticed) | `sheet`: variants side by side in one labelled picture, each edit's errors reported |

## Install (once)

On the computer the renders run on (Windows, Mac or Linux), with **Google Chrome or Microsoft
Edge** installed (Edge comes with Windows):

1. Download **[easycad.mcpb](https://jasperkrebs.github.io/easycad/connector/easycad.mcpb)**.
2. Open it (double-click), or in the Claude desktop app: **Settings → Extensions → Install
   extension…** and pick the file. Install.
3. In a new chat, ask "what's the EasyCAD status?": the first call starts the app in the
   connector's own browser (a few seconds) and says which graphics card renders.

**Claude Code** (instead of, or as well as, the desktop app), with Node 18 or newer:

```powershell
New-Item -ItemType Directory -Force "$HOME\.easycad" | Out-Null; Invoke-WebRequest https://jasperkrebs.github.io/easycad/connector/launcher.mjs -OutFile "$HOME\.easycad\launcher.mjs"; claude mcp add --scope user easycad -- node "$HOME\.easycad\launcher.mjs"
```

(On a Mac or Linux: `mkdir -p ~/.easycad && curl -o ~/.easycad/launcher.mjs
https://jasperkrebs.github.io/easycad/connector/launcher.mjs && claude mcp add --scope user
easycad -- node ~/.easycad/launcher.mjs`.)

## Updates: nothing to do

- The extension holds only a **launcher**. Each time Claude starts the connector, the launcher
  fetches the newest connector (`connector/easycad-mcp.mjs`) from the site and runs it; offline,
  it runs the one it fetched last (`~/.easycad/easycad-mcp.mjs`).
- The connector opens the **live app**, so the engine, templates and renderer are always the
  ones deployed from `main`.
- So every merge to `main` updates both, the next time Claude starts the connector (a new chat,
  or restarting the desktop app). Reinstall the `.mcpb` only if the docs or dev log say its
  launcher changed (rare).

## Using it

Talk as you would to the in-app chat, with paths: "open `C:\Users\…\Mosso\Mosso_lamp_300.easycad`,
make the cone bordeaux and render it from slightly below with a wall behind". From the phone,
the same chat in the Claude app reaches the desktop app on the laptop (it must be on, awake and
signed in); files you attach land where that chat can read them.

The tools (the connector's guide, `easycad_guide`, is the agent's skill: `web/connector/SKILL.md`):

| Tool | Does |
|---|---|
| `easycad_status` | starts the app if needed; what's open, the graphics card, the folder |
| `open_project` / `save_project` | a `.easycad` from / to disk (its folder is where files go) |
| `list_settings` / `set_settings` | the settings window, by name and value (filter: `cone.`, `opening`…) |
| `read_recipe` / `edit_recipe` / `write_recipe` | the recipe itself |
| `set_looks` | each part's colour, opacity, plastic; the bulb |
| `render_settings` | light, lumens, room, exposure, camera, wall/floor/ceiling, quality, denoise |
| `set_assembly` | taken apart (0–1) |
| `look` | the 3D view, four sides, instant |
| `sheet` | variants side by side in one picture (`look` or a quick render each) |
| `render` / `render_status` / `stop_render` | a path-traced picture: PNG, denoised PNG and its `.easycad`, written next to the project |
| `export_files` | G-code (and `.gcode.3mf` for Bambu Connect on the P1P) and the recipe's exports |
| `set_printer` | printer, material, machine settings, the scale the print is saved at (10 for 1:10) |

Settings it can be given:
- `EASYCAD_URL` (another copy of the app, e.g. `http://localhost:8080/` from
  `scripts/serve.sh`);
- `EASYCAD_BROWSER` (the browser's path);
- `EASYCAD_FOLDER` (where files go before a project is opened; default `~/EasyCAD`);
- `EASYCAD_SHOW=1` (a visible browser window, to watch).

## How it's built

- **`window.easycad`** (`web/js/api.js`): the app's commands, each one call returning plain
  data, sharing the Chat tab's code (`checkValues` in `settings.js`, `applyEdits` and
  `runStatus` in `agent.js`). Any browser agent can use it directly (one JavaScript call each).
- **The connector** (`web/connector/easycad-mcp.mjs`): MCP over stdio, the browser over its
  DevTools pipe (`--remote-debugging-pipe`), no packages. Long jobs (`render`, `sheet`) go on
  after their call returns and write their own files.
- **The extension** (`web/connector/easycad.mcpb`, built by `node scripts/build-connector.mjs`
  from `manifest.json` and `launcher.mjs`; `scripts/connector.test.mjs` fails when it's out of
  date).
- Tests: `node --test scripts/connector.test.mjs` (CI). The whole loop, a browser rendering, was
  run by hand (an MCP client script against `scripts/serve.sh`); it needs a browser, so it isn't
  in CI.

## The claude.ai connector: sketching from anywhere (10 Dec 2026)

It runs on Cloudflare (below), or on a computer of your own that stays on, which adds renders
([mac-server.md](mac-server.md)).

For prototyping and sketching with Claude on claude.ai (the phone app too), with no computer on.
It runs the real engine on Cloudflare and keeps your projects there; it draws pictures but
doesn't render (renders need a graphics card: the app's Render tab, or the desktop connector).

**Set up once:**
1. Cloudflare: turn on **Workers Paid** ($5 a month: dashboard → Workers & Pages → Plans). The
   engine needs about 0.1 s of computing a run; the free plan allows 0.01 s.
2. Merge to `main`: CI deploys it (`easycad-connector`) with the AI proxy's secrets, and its log
   says where: `https://easycad-connector.<your subdomain>.workers.dev`.
3. claude.ai → **Settings → Connectors → Add custom connector**: name "EasyCAD", address
   `https://easycad-connector.<your subdomain>.workers.dev/mcp/<EASYCAD_PASSWORD>` (the same
   password as the app's AI proxy). No sign-in step: the password in the address is the key, so
   keep the address to yourself. A new password (the repository secret) takes effect on the next
   deploy; then change the address in claude.ai.
4. Turn it on in a chat (the tools menu), on the phone too.

**Updates:** none: every push to `main` deploys it again; the tools and the guide come with it.

**What it can do** (22 tools; 25 on the Mac, with renders):
- **Projects:** `list_projects`, `new_project` (from a template, or from a recipe Claude
  writes: anything to print, not only what the templates make), `import_project` (a `.easycad`
  you attach in the chat), `copy_project` (a variant to keep), `delete_project`.
- **Change:** `list_settings` (with a filter), `set_settings`, `set_colors`, `read_recipe`,
  `edit_recipe`, `write_recipe`; `language_reference` (the recipe language and every step,
  from the engine, and the G1's limits: the in-app chat's reference).
- **See:** `look` (shaded drawings: 3/4, front, a cut through the axis showing the shades
  inside each other, top; or any angle) and `compare` (up to 16 variants or projects side by
  side, to one scale: settings tried without keeping them, or kept variants). About 0.3 s each.
- `summary`: errors, size, and per part layers, extrusion, grams and minutes.
- **G-code:** `set_printer` (P1P, Ginger G1 or the robot, its machine settings or a material
  preset, kept in the project as the Print tab keeps them) and `export_gcode`: EasyCAD's own
  G-code writer and checks, a download link (kept 30 days, `<connector>/d/<id>/<file>`), the
  first lines. "A cylinder of 10 turns, layer 2, line 5" becomes a recipe with those as
  settings, then its G-code: Claude is told never to write G-code itself.
- **Feature requests:** `request_feature` (only once you've said yes in the chat; filed through
  the AI proxy, or a filled-in GitHub page to file with one tap) and `feature_requests`.
- **`open_in_app`**: a link that opens the project in EasyCAD on the device you're on, with
  its settings, printer and colours, to see it in 3D, tune it or render it. The link carries a
  copy kept 30 days (`<connector>/f/<random id>`); the app opens it as Open does. Save it
  there to keep it as a file.

**How it's built:** `cloud-connector/`:
- `server.js`: MCP (JSON-RPC over HTTP POST, plain JSON answers), the tools, sharing the Chat
  tab's code (`checkValues`, `applyEdits`, `runStatus`) and the file helpers of `templates.js`;
- `picture.js`: a software rasteriser and PNG writer, no packages;
- `worker.js`: the engine (`web/pkg`), the projects, links and exported files (in 1 MB
  pieces, under SQLite's 2 MB a value) in one Durable Object's SQLite, `/mcp/<password>`
  (compared in constant time), `/f/<id>` and `/d/<id>/<file>`;
- `wrangler.toml`.

Tests: `node --test cloud-connector/server.test.mjs` (CI; the real engine, a store in memory).
By hand: `wrangler dev` with the Worker (Cloudflare's runtime) and both kinds of link opened in
the app in Chromium.

## Not yet

- **Renders on Cloudflare:** none (no graphics card); the Mac server has them.
- **The two connectors don't share projects:** the desktop one works on files on the computer,
  the claude.ai one keeps its own (`import_project` and `open_in_app` move them across).
- The connector's browser keeps its own storage (`~/.easycad/browser`): projects opened there
  don't show in your own browser's EasyCAD, and the other way round (the files are the link).
