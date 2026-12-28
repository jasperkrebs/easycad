# The EasyCAD computer: the connector on a Mac that stays on

The claude.ai connector ([agents.md](agents.md)) can run on a computer of your own instead of
Cloudflare: the owner's 2019 MacBook Pro 16, or any Mac (or Linux or Windows computer) with
Node 20 or newer. The same tools and the same addresses, plus **renders**: the Mac has a
graphics card, so claude.ai can queue path-traced renders on it, from the phone, with nobody at
the Mac. No monthly cost; your projects stay at home.

What does the work where:
- **Claude** (the thinking) runs at Anthropic, as always;
- **the Mac** runs EasyCAD: the engine (designs, pictures, G-code) and the renders;
- **the tunnel** (Tailscale Funnel, or Cloudflare Tunnel) only gives the Mac a public HTTPS
  address, so claude.ai's servers can reach it without opening the router.

## Where we left off (13 Dec 2026)

Everything below is built and tested on Linux, in pull request
[#130](https://github.com/jasperkrebs/easycad/pull/130). Nothing has run on a Mac yet.

**Done (nothing to do):**
- the server (`cloud-connector/node.mjs`): the claude.ai connector's tools (projects, settings,
  recipes, pictures, comparisons, G-code, "open in EasyCAD" links), projects as files on the Mac;
- renders from claude.ai: a queue on the Mac's graphics card, with download links;
- feature requests from the chat (`request_feature`, `feature_requests`);
- `install.sh` (sets it all up) and `update.sh` (keeps it up to date every night);
- the tests, in CI.

**Still to do, in order** (each step is below):
1. Merge pull request #130. The installer is downloaded from `main`, so it isn't there until
   then.
2. Get the MacBook ready: macOS updated, plugged in, Node, Chrome, Tailscale.
3. Run the installer in Terminal.
4. Add the address in claude.ai.
5. The settings that keep it running (System Settings and Tailscale).
6. Try it from the phone (the checklist in step 6).
7. If anything fails, tell the general manager (a Claude Code session on this repo); the first
   run on a Mac is the real test.
8. Optional: the `FEATURE_REQUEST_TOKEN` secret, so Claude can file feature requests by itself.

**Cloudflare or the Mac?** Both run the same connector. The Mac costs nothing a month and
renders; Cloudflare (Workers Paid, $5 a month) is always up and needs no machine. You can add
both in claude.ai, or start on one and move: projects move as `.easycad` files.

## Step 1: merge the pull request

On github.com, open pull request #130 and press **Merge**. The deploy runs by itself (the
Actions tab); when it's green, `https://jasperkrebs.github.io/easycad/` has the new app and the
installer is online.

## Step 2: the MacBook

1. **macOS**: System Settings → General → Software Update; install what's there.
2. **Power and network**: plug it in where it can stay, on a cable to the router if you can
   (Wi-Fi works too). It runs with the lid open, or closed with a screen, keyboard and mouse
   attached.
3. **Node**: from [nodejs.org](https://nodejs.org), the **LTS** download for macOS (the
   `.pkg`); install it. Check it in Terminal (Applications → Utilities → Terminal):
   ```bash
   node -v
   ```
   It should say v20 or higher.
4. **Google Chrome**: from google.com/chrome, into Applications; open it once. Renders run in a
   hidden Chrome on the graphics card; everything else works without it.
5. **Tailscale**: from [tailscale.com/download/mac](https://tailscale.com/download/mac);
   install, open it and **sign in** (Google is fine). It's free for personal use, and gives the
   Mac its public address.
6. **Apple's command line tools** (for git): the installer asks for them if they're missing.
   A window pops up: press Install, then run the installer again.

## Step 3: the installer

In Terminal, paste this and press Enter:
```bash
curl -fsSL https://raw.githubusercontent.com/jasperkrebs/easycad/main/cloud-connector/mac/install.sh | bash
```
It goes through six steps and says what it's doing at each:

| Step | What it does | What you do |
|---|---|---|
| 1/6 What it needs | checks git, Node, Chrome | if it stops, install what it names and run it again |
| 2/6 The code and the engine | the code into `~/EasyCAD-server`, the engine from the live site | wait about a minute |
| 3/6 Settings | makes a password, in `~/.easycad/server.json` | nothing |
| 4/6 Starting with the Mac | the connector starts with the Mac and updates at 04:17 every night | nothing; it should say "The connector runs" |
| 5/6 Staying on | no sleep, starts again after a power cut | answer **y**, then type the Mac's password (nothing shows while you type) |
| 6/6 The address | turns on Tailscale Funnel | answer **y**. The first time, Tailscale prints a link: open it and allow Funnel. If the installer then says Funnel isn't on yet, run it again |

It ends with:
```
Done. In claude.ai: Settings → Connectors → Add custom connector, name EasyCAD, address:
  https://<your-mac>.<tailnet>.ts.net/mcp/<password>
```
Copy that address. It is the key to the connector, so don't share it. To see it again, run the
installer again: that's safe, it keeps the password.

## Step 4: claude.ai

1. On claude.ai (computer or phone): **Settings → Connectors → Add custom connector**.
2. Name: **EasyCAD**. Address: the one from step 3. Add.
3. In a chat, open the tools menu by the message box and turn **EasyCAD** on.
4. If you also add the Cloudflare connector, name them apart (EasyCAD Mac, EasyCAD Cloud).

## Step 5: the settings that keep it running

- **Users & Groups → Automatically log in as** your user. The connector runs while you're
  logged in (which is also what gives Chrome the graphics card), so it comes back by itself
  after a power cut only with this on. macOS doesn't allow automatic login while FileVault is
  on: turn FileVault off (Privacy & Security), or accept typing the password once after a
  power cut.
- **Battery → Options**: "Optimise battery charging" on, or install AlDente and cap charging
  at 80 %. A Mac on the charger all the time wears out, and can swell, its battery.
- **Tailscale**: set it to start at login. In its [admin console](https://login.tailscale.com/admin/machines),
  open this Mac's menu and choose **Disable key expiry**: otherwise its sign-in ends after 180
  days (the default) and claude.ai can't reach the connector until you sign in again.
- **Lock Screen**: the display can turn off whenever you like; that doesn't stop the
  connector. The installer has already turned off sleep.

## Step 6: is it working?

On the Mac, open `http://127.0.0.1:8787/` in a browser: it should answer. Then, from the phone,
in a claude.ai chat with EasyCAD turned on, try these in turn:
1. "Which EasyCAD templates are there?": a list.
2. "Make a cylinder, radius 50, 10 turns at layer height 2 and line width 5, for the Ginger
   G1, and give me the G-code": a download link.
3. "Show it from the front": a picture.
4. Attach one of your `.easycad` files and ask "keep this and render a quick preview with the
   light on": the render runs on the Mac (a few minutes), then a picture and download links.
5. "Open it in EasyCAD": a link that opens the project in the app.

## Step 7: when something fails

- The logs are `~/Library/Logs/easycad-connector.log` and `easycad-update.log`. Open them in
  Console, or in Terminal:
  ```bash
  tail -50 ~/Library/Logs/easycad-connector.log
  ```
- Start a Claude Code session on this repo, paste what the installer printed and the end of
  the log, and say what you tried. The log never shows the password, so it's safe to paste.
  Don't paste `server.json`: that holds the password.
- What most likely needs fixing on a first run: Chrome not getting the graphics card (renders
  slow or failing; the log says which GPU it got), Tailscale's Funnel permission, or launchd
  not finding Node.

## Step 8 (optional): feature requests filed by Claude

When EasyCAD can't make something, Claude proposes a feature request and, after you say yes,
files it as a GitHub issue. That needs the `FEATURE_REQUEST_TOKEN` secret on the app's AI proxy
([feature-requests.md](feature-requests.md)). Without it, Claude gives you a link to a
filled-in GitHub page instead, and you file it with one tap.

## Every day: nothing

- **Updates:** every night `update.sh` takes the code at the commit the live site was built
  from (the site's `config.json`) and the site's engine, and restarts the connector when
  something changed. To update right away:
  ```bash
  ~/EasyCAD-server/cloud-connector/mac/update.sh
  ```
- **Is it running?** Open `http://127.0.0.1:8787/` on the Mac; the log is
  `~/Library/Logs/easycad-connector.log`.
- **Projects:** `~/.easycad/server/projects`, one `.easycad` file each, which you can also
  open in the app. Downloads (G-code, renders) are in `~/.easycad/server/files` and go after
  30 days.
- **A new password:** change it in `~/.easycad/server.json`, run `install.sh` again, then
  change the address in claude.ai.
- **Stop it:**
  ```bash
  launchctl bootout gui/$(id -u)/com.easycad.connector
  ```
  `install.sh` starts it again.

## What it adds to the claude.ai connector

- `render`, `render_status`, `stop_render`. A queue, one render at a time, each in a headless
  Chrome on the Mac's graphics card (the desktop connector's browser driver, with a profile of
  its own: both connectors can run on the Mac). It keeps the picture, the denoised one and the
  project file it was made from, as download links. Claude sees a small copy. A final render
  takes minutes, and the call returns with its progress; `render_status` waits for it.
- Feature requests (`request_feature`, also on Cloudflare): Claude files one only after you
  say yes in the chat. It goes through the app's AI proxy, as the in-app chat's do (step 8).
  `feature_requests` lists them and where each is.

## Instead of Tailscale: Cloudflare Tunnel

If you have a domain on Cloudflare:
1. Install `cloudflared` (`brew install cloudflared`).
2. Make a tunnel to `http://127.0.0.1:8787` with a hostname such as
   `easycad.yourdomain.com` (Cloudflare's dashboard: Zero Trust → Networks → Tunnels).
3. Put `"publicUrl": "https://easycad.yourdomain.com"` in `~/.easycad/server.json`, then run
   `install.sh` again.

## How it's built

- `cloud-connector/node.mjs`: the server. Node's `http`, the same `route()` as the Worker
  (`routes.js`), projects, links and downloads as files (each written whole or not at all),
  and settings from `server.json` or the environment (`EASYCAD_PASSWORD`, `PORT`,
  `EASYCAD_PUBLIC_URL`, `EASYCAD_DATA`, `EASYCAD_RENDER=0`). It listens on 127.0.0.1 only, so
  the tunnel is the way in.
- `cloud-connector/renderer.mjs`: the render queue, with `Browser` and `SHRINK` from
  `web/connector/easycad-mcp.mjs`, and its own browser profile (`EASYCAD_PROFILE`).
- `cloud-connector/mac/install.sh` and `update.sh`: two launchd agents,
  `com.easycad.connector` (kept alive) and `com.easycad.update` (nightly).
- Tests: `node --test cloud-connector/node.test.mjs` (in CI): the store, the addresses, the
  queue with a stand-in browser, feature requests, settings. Run by hand on Linux: the server
  with a real headless Chromium rendering a preview through MCP calls, its downloads, and
  `update.sh` against the live site. **Not yet run on a Mac:** `install.sh`, launchd, Tailscale
  and Chrome on the Mac's graphics card are untried.
