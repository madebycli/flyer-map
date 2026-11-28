// Flyer Map: the app, offline. One cache per build (BUILD is a hash over the files, set by scripts/fm-web-sw.mjs), filled all or nothing when
// the worker installs; the files of the app come from it first. Pieces of map are named by their bytes and never change: they are kept in a
// cache of their own once loaded, so a Gebiet seen once has its houses without network. The directory and the Aktion (/v6/, the rest of /v7/)
// always go to the network: what is true is the server's to say, and the device keeps its own edits itself.
const BUILD = '__BUILD__';
const CACHE = `fm-app-${BUILD}`;
const PIECES = 'fm-pieces';
const FILES = __FILES__;

// A host may answer a file with a redirect (Cloudflare's assets send /index.html on to /). A browser refuses to use a redirected response
// for a navigation, so what is kept is a plain copy of the final answer, under the name the app asks for.
async function keep(cache, file) {
  const request = new Request(file, { cache: 'reload' });
  const response = await fetch(request);
  if (!response.ok) throw new Error(`${file}: ${response.status}`);
  const plain = response.redirected ? new Response(await response.blob(), { status: response.status, statusText: response.statusText, headers: response.headers }) : response;
  await cache.put(request, plain);
}

self.addEventListener('install', (event) => {
  // all or nothing: one file missing fails the install, and the old build stays
  event.waitUntil(caches.open(CACHE).then((c) => Promise.all(FILES.map((f) => keep(c, f)))).then(() => self.skipWaiting()));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k.startsWith('fm-app-') && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (url.origin !== location.origin) return;
  if (url.pathname.startsWith('/v7/pieces/')) {
    event.respondWith(caches.open(PIECES).then(async (c) => {
      const hit = await c.match(request);
      if (hit) return hit;
      const fresh = await fetch(request);
      if (fresh.ok) await c.put(request, fresh.clone());
      return fresh;
    }));
    return;
  }
  if (url.pathname.startsWith('/v6/') || url.pathname.startsWith('/v7/')) return;
  if (request.mode === 'navigate') {
    const index = new URL('index.html', self.registration.scope).href;
    event.respondWith(fetch(request).catch(() => caches.match(index, { cacheName: CACHE })));
    return;
  }
  event.respondWith(caches.match(request, { cacheName: CACHE, ignoreSearch: true }).then((hit) => hit || fetch(request)));
});
