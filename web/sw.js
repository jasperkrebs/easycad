/* Offline cache for the app shell, same approach as EasyGCode's sw.js.
 *
 * Network-first for everything on this site, revalidating past the HTTP cache, so a plain
 * refresh always gets the latest deploy when online. The cache is only the offline fallback.
 * One fixed cache name: nothing to bump per release. ASSETS lists every shipped file the app
 * runs on (scripts/settings.test.mjs checks it against web/), so it works offline once opened.
 * The templates come from templates/index.json, which the app can change (docs/templates.md):
 * install saves the ones it lists.
 */
const CACHE = 'easycad';
const ASSETS = [
  './',
  './index.html',
  './styles.css',
  './manifest.webmanifest',
  './config.json',
  './js/agent.js',
  './js/api.js',
  './js/app.js',
  './js/batch.js',
  './js/beads.js',
  './js/chat.js',
  './js/chat-text.js',
  './js/denoise-prep.js',
  './js/curve-editor.js',
  './js/dom.js',
  './js/engine.js',
  './js/engine.worker.js',
  './js/fixture.js',
  './js/fixture-mesh.js',
  './js/language-guide.js',
  './js/light2d.js',
  './js/light.worker.js',
  './js/materials.js',
  './js/parts.js',
  './js/print.js',
  './js/recipe.js',
  './js/render.js',
  './js/requests.js',
  './js/settings.js',
  './js/sketcher.js',
  './js/petal.js',
  './js/coil.js',
  './js/coil-physics.js',
  './js/glass.js',
  './js/profile-editor.js',
  './js/fruit-bowl.js',
  './js/vessel.js',
  './js/gallery.js',
  './js/templates.js',
  './js/template-changes.js',
  './js/view-size.js',
  './js/viewport.js',
  './js/wall.js',
  './templates/index.json',
  './pkg/easycad_wasm.js',
  './pkg/easycad_wasm_bg.wasm',
  './vendor/anthropic/anthropic-sdk.min.mjs',
  './vendor/three/three.module.js',
  './vendor/three/three.core.js',
  './vendor/three/addons/controls/OrbitControls.js',
  './vendor/three/addons/lines/Line2.js',
  './vendor/three/addons/lines/LineGeometry.js',
  './vendor/three/addons/lines/LineMaterial.js',
  './vendor/three/addons/lines/LineSegments2.js',
  './vendor/three/addons/lines/LineSegmentsGeometry.js',
  './vendor/three/addons/postprocessing/Pass.js',
  './vendor/three-mesh-bvh/index.module.js',
  './vendor/three-gpu-pathtracer/index.module.js',
  './vendor/oidn-web/oidn.js',
  './icons/icon-192.png',
  './icons/icon-512.png',
  './icons/icon-maskable-512.png',
];

self.addEventListener('install', (e) => {
  e.waitUntil(
    caches
      .open(CACHE)
      .then((c) =>
        c.addAll(ASSETS).then(() =>
          fetch('./templates/index.json', { cache: 'no-cache' })
            .then((r) => r.json())
            .then((j) => c.addAll((j.templates || []).map((t) => `./templates/${t.id}.easycad`)))
            .catch(() => {}),
        ),
      )
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (e) => {
  if (e.request.method !== 'GET') return;
  const url = new URL(e.request.url);
  if (url.origin !== self.location.origin) return;
  const isNav = e.request.mode === 'navigate';
  e.respondWith(
    fetch(e.request, { cache: 'no-cache' })
      .then((resp) => {
        // Never let a 404/500 from a half-finished deploy overwrite a good cached copy.
        if (resp.ok) {
          const copy = resp.clone();
          caches.open(CACHE).then((c) => c.put(e.request, copy)).catch(() => {});
        }
        return resp;
      })
      .catch(() =>
        // Deployed URLs carry ?v=<version> (scripts/stamp-version.py): offline, any version will do.
        caches.match(e.request, { ignoreSearch: true }).then((hit) => hit || (isNav ? caches.match('./index.html') : undefined)),
      ),
  );
});
