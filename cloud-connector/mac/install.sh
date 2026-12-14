#!/bin/bash
# Sets up the EasyCAD connector on a Mac that stays on (docs/mac-server.md). Run it once, in
# Terminal, as the user the Mac logs in as:
#
#   curl -fsSL https://raw.githubusercontent.com/jasperkrebs/easycad/main/cloud-connector/mac/install.sh | bash
#
# It asks before each change to the Mac's settings. Running it again is safe: it keeps the
# password and brings everything up to date.
set -euo pipefail
REPO_URL="https://github.com/jasperkrebs/easycad.git"
REPO_DIR="$HOME/EasyCAD-server"
CONF_DIR="$HOME/.easycad"
CONF="$CONF_DIR/server.json"
AGENTS="$HOME/Library/LaunchAgents"
LOGS="$HOME/Library/Logs"
PORT=8787
say() { printf '\n\033[1m%s\033[0m\n' "$*"; }
ask() { local a; read -r -p "$1 [y/N] " a </dev/tty; [[ "$a" =~ ^[Yy] ]]; }

say "1/6 What it needs"
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Git comes with Apple's command line tools: a window asks to install them. Run this script again after."
  xcode-select --install || true
  exit 1
fi
NODE="$(command -v node || true)"
if [ -z "$NODE" ] || [ "$("$NODE" -p 'process.versions.node.split(".")[0]')" -lt 20 ]; then
  echo "Node 20 or newer is needed: install the LTS from https://nodejs.org (or: brew install node), then run this again."
  exit 1
fi
if [ ! -d "/Applications/Google Chrome.app" ] && [ ! -d "/Applications/Microsoft Edge.app" ]; then
  echo "Renders need Google Chrome (or Edge): https://www.google.com/chrome. Without it, everything but renders works."
fi
echo "Node $("$NODE" -v) at $NODE"

say "2/6 The code and the engine"
if [ ! -d "$REPO_DIR/.git" ]; then git clone --quiet "$REPO_URL" "$REPO_DIR"; fi
EASYCAD_REPO_DIR="$REPO_DIR" bash "$REPO_DIR/cloud-connector/mac/update.sh"

say "3/6 Settings ($CONF)"
mkdir -p "$CONF_DIR"
chmod 700 "$CONF_DIR"
if [ ! -f "$CONF" ]; then
  password="$(openssl rand -hex 16)"
  printf '{\n  "password": "%s",\n  "port": %s,\n  "publicUrl": "",\n  "render": true\n}\n' "$password" "$PORT" >"$CONF"
  chmod 600 "$CONF"
  echo "Made a password (it's the last part of the connector's address)."
fi
setting() { "$NODE" -e "const c=require('$CONF'); process.stdout.write(String(c['$1'] ?? ''))"; }

say "4/6 Starting with the Mac, updating every night"
mkdir -p "$AGENTS" "$LOGS"
cat >"$AGENTS/com.easycad.connector.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.easycad.connector</string>
  <key>ProgramArguments</key><array><string>$NODE</string><string>$REPO_DIR/cloud-connector/node.mjs</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>10</integer>
  <key>StandardOutPath</key><string>$LOGS/easycad-connector.log</string>
  <key>StandardErrorPath</key><string>$LOGS/easycad-connector.log</string>
</dict></plist>
PLIST
cat >"$AGENTS/com.easycad.update.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.easycad.update</string>
  <key>ProgramArguments</key><array><string>/bin/bash</string><string>$REPO_DIR/cloud-connector/mac/update.sh</string></array>
  <key>EnvironmentVariables</key><dict><key>PATH</key><string>/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin</string></dict>
  <key>StartCalendarInterval</key><dict><key>Hour</key><integer>4</integer><key>Minute</key><integer>17</integer></dict>
  <key>StandardOutPath</key><string>$LOGS/easycad-update.log</string>
  <key>StandardErrorPath</key><string>$LOGS/easycad-update.log</string>
</dict></plist>
PLIST
for job in connector update; do
  launchctl bootout "gui/$(id -u)/com.easycad.$job" 2>/dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$AGENTS/com.easycad.$job.plist"
done
sleep 2
if curl -fsS "http://127.0.0.1:$PORT/" >/dev/null; then echo "The connector runs (log: $LOGS/easycad-connector.log)."; else echo "The connector didn't answer: see $LOGS/easycad-connector.log"; fi

say "5/6 Staying on"
echo "The Mac shouldn't sleep, and should start again after a power cut. The screen can still turn off."
if ask "Change the power settings (asks for your Mac password)?"; then
  sudo pmset -a sleep 0 disksleep 0 autorestart 1 womp 1
  sudo pmset -c displaysleep 10
  echo "Done. Also, in System Settings: Battery → Options → \"Optimise battery charging\" on (or cap charging at 80 % with AlDente), and Users & Groups → \"Automatically log in as\" you, so it comes back after a restart."
fi

say "6/6 The address for claude.ai"
TS="$(command -v tailscale || true)"
[ -z "$TS" ] && [ -x /Applications/Tailscale.app/Contents/MacOS/Tailscale ] && TS=/Applications/Tailscale.app/Contents/MacOS/Tailscale
public="$(setting publicUrl)"
if [ -z "$public" ] && [ -n "$TS" ]; then
  if ask "Put the connector on the internet with Tailscale Funnel (port $PORT)?"; then
    "$TS" funnel --bg "$PORT" || echo "Funnel isn't on yet: follow the link above to allow it, then run this script again."
    host="$("$TS" status --json 2>/dev/null | "$NODE" -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{try{process.stdout.write(JSON.parse(s).Self.DNSName.replace(/\.$/,""))}catch{}})')"
    if [ -n "$host" ]; then
      public="https://$host"
      "$NODE" -e "const fs=require('fs');const c=JSON.parse(fs.readFileSync('$CONF','utf8'));c.publicUrl='$public';fs.writeFileSync('$CONF',JSON.stringify(c,null,2)+'\n')"
      launchctl kickstart -k "gui/$(id -u)/com.easycad.connector"
    fi
  fi
fi
if [ -n "$public" ]; then
  say "Done. In claude.ai: Settings → Connectors → Add custom connector, name EasyCAD, address:"
  echo "  $public/mcp/$(setting password)"
  echo "Keep it to yourself: the password in it is the key."
else
  echo "No public address yet. Install Tailscale (https://tailscale.com/download/mac, sign in), then run this script again;"
  echo "or use a Cloudflare Tunnel to http://127.0.0.1:$PORT and put its address in $CONF as \"publicUrl\" (docs/mac-server.md)."
fi
