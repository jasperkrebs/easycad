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
| `set_printer` | printer, material, machine settings |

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

## Not yet

- **A connector on claude.ai** for a phone with the computer off: a remote MCP server (with
  sign-in) running the engine for recipes, settings and G-code; renders still need a computer's
  graphics card (a queue it picks up). Next, if wanted.
- The connector's browser keeps its own storage (`~/.easycad/browser`): projects opened there
  don't show in your own browser's EasyCAD, and the other way round (the files are the link).
