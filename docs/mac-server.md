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

## Set it up (once, about 15 minutes)

1. On the Mac, install:
   - **Node** (the LTS, from nodejs.org);
   - **Google Chrome** (for renders);
   - **Tailscale** (tailscale.com/download/mac). Sign in with Google or GitHub; it's free for
     personal use.
2. Open Terminal and run:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/jasperkrebs/easycad/main/cloud-connector/mac/install.sh | bash
   ```
   It works in six steps and asks before each change to the Mac's settings:
   - it checks what's needed;
   - it gets the code into `~/EasyCAD-server` and the engine from the site;
   - it makes a password in `~/.easycad/server.json`;
   - it starts the connector with the Mac, and updates it every night at 04:17;
   - it turns off sleep and restarts the Mac after a power cut;
   - it turns on Tailscale Funnel.

   The first time, Tailscale asks you to allow Funnel: it shows a link, so open it, allow
   Funnel, and run the line again.
3. It ends with the address, `https://<mac>.<tailnet>.ts.net/mcp/<password>`. In claude.ai, go
   to **Settings → Connectors → Add custom connector**, name it EasyCAD and paste that address.
   Then turn it on in a chat (the tools menu), on the phone too.
4. In System Settings:
   - **Users & Groups → Automatically log in as** you, so the connector comes back after a
     restart (it runs when you're logged in, which is also what gives Chrome the graphics card);
   - **Battery → Options:** optimised charging on (or AlDente capping charging at 80 %). A Mac
     on the charger all the time wears its battery.
   - Leave the lid open, or closed with a screen attached.

Running `install.sh` again is safe: it keeps the password and updates everything.

## Every day: nothing

- **Updates:** every night `update.sh` takes the code at the commit the live site was built
  from (the site's `config.json`) and the site's engine, and restarts the connector when
  something changed. To update right away:
  ```bash
  ~/EasyCAD-server/cloud-connector/mac/update.sh
  ```
- **Is it running?** Open `http://127.0.0.1:8787/` on the Mac; the log is
  `~/Library/Logs/easycad-connector.log`. Addresses in the log never show the password.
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
  say yes in the chat. It goes through the app's AI proxy, as the in-app chat's do. That
  needs the `FEATURE_REQUEST_TOKEN` secret ([feature-requests.md](feature-requests.md));
  until then, Claude gives a link to a filled-in GitHub page to file with one tap.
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
