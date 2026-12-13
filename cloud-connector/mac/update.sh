#!/bin/bash
# Brings the EasyCAD connector on this computer up to the live app: the code at the commit the
# site runs, and the engine the site serves (web/pkg isn't in git). Restarts the connector when
# something changed. Run by launchd every night (install.sh), or by hand. docs/mac-server.md.
set -euo pipefail
SITE="${EASYCAD_URL:-https://jasperkrebs.github.io/easycad/}"
REPO_DIR="${EASYCAD_REPO_DIR:-$HOME/EasyCAD-server}"
cd "$REPO_DIR"
before="$(git rev-parse HEAD 2>/dev/null || echo none)"

# The commit the live site was built from (its config.json), else main's newest.
version="$(curl -fsSL "${SITE}config.json" | sed -n 's/.*"version": *"\([0-9a-f]\{7,40\}\)".*/\1/p' || true)"
git fetch --quiet origin main
if [ -n "$version" ] && git cat-file -e "$version^{commit}" 2>/dev/null; then
  git checkout --quiet --detach "$version"
else
  git checkout --quiet --detach origin/main
fi
after="$(git rev-parse HEAD)"

# The engine, from the site (the same build as the app).
mkdir -p web/pkg
for f in easycad_wasm.js easycad_wasm_bg.wasm; do
  curl -fsSL "${SITE}pkg/$f" -o "web/pkg/$f.new"
done
changed=0
for f in easycad_wasm.js easycad_wasm_bg.wasm; do
  if ! cmp -s "web/pkg/$f.new" "web/pkg/$f" 2>/dev/null; then changed=1; fi
  mv "web/pkg/$f.new" "web/pkg/$f"
done

if [ "$before" != "$after" ] || [ "$changed" = 1 ]; then
  echo "$(date '+%F %T') updated to ${after:0:7}"
  # Restart the connector (launchd starts it again) when it runs under launchd.
  if command -v launchctl >/dev/null && launchctl print "gui/$(id -u)/com.easycad.connector" >/dev/null 2>&1; then
    launchctl kickstart -k "gui/$(id -u)/com.easycad.connector"
  fi
else
  echo "$(date '+%F %T') up to date (${after:0:7})"
fi
