# Thread Lampshade Sketcher

The sketcher is a stand-alone design page for the thread lampshades: `web/sketcher/index.html`,
served with the app at `…/sketcher/`. It was built as a Claude artifact (Nov 2026) and moved into
the repo as one self-contained HTML file. It draws and exports; it doesn't make G-code. The app's
**Petal** template opens its settings files ([petal.md](petal.md)).

## What it does

- **Lamp types:** pendant, floor lamp (printed upside down, wave-shaped opening in the rim for the
  cord), linear pendant (long tube on an LED profile, aluminium end caps, hanging or standing on a
  foot).
- **Shape:** profile editor with handles and corners, presets (Globe with separate top and bottom
  openings, Cylinder, Taper, Bulge, Bell, Lantern, Funnel, Flare, Soft flare, Step, Cone), max
  diameter in mm.
- **Wings:** entry points, gaps, wing growth curve, max overhang (up to 80°), gradual emergence
  from the wall, wing path to the socket (curve drawn to true scale, red where steeper than the
  max overhang).
- **Mounting:** wings thread straight onto the socket (E27 2.5 mm / E14 2.0 mm pitch = layer
  height), grip hidden below the top, crease or full wings above it; or a separate vase-mode
  screw part. Z by angle (true helix) or by path length.
- **Checks:** overhang, grip formed, bulb clearance, socket hidden, finger room, tip-over angle.
- **Export:** a zip with the print files (print orientation) and the assembly (shade, socket,
  bulb, caps, LED profile, wires…) as one OBJ with named objects plus STLs; settings as JSON;
  named designs kept in the browser.

## How it's built

One HTML file, no build step: the geometry code (spiral path per layer, wings, true-helix Z,
bead tube mesh, STL/zip writers) in a plain script, the UI as an ES module. three.js comes from
`web/vendor/three/` (no CDN). Inside claude.ai it saves files through the artifact's downloads
capability; elsewhere through an ordinary browser download.

It's a sketching tool, so unlike the app it shows hints and explanations on screen.

The coil lamps have a sketcher of their own, built the same way: [coil.md](coil.md).
