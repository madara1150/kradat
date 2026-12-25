// Keeps a copy of the app so it opens even when the small local server is not running.
const NAME = 'kradat';
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()));
self.addEventListener('fetch', e => {
  const u = new URL(e.request.url);
  if (e.request.method !== 'GET' || u.origin !== location.origin || u.pathname.startsWith('/update')) return;
  e.respondWith((async () => {
    const c = await caches.open(NAME);
    try {
      const r = await fetch(e.request, { cache: 'no-cache' });
      if (r.ok) c.put(e.request, r.clone());
      return r;
    } catch (x) {
      const r = await c.match(e.request, { ignoreSearch: true });
      if (r) return r;
      throw x;
    }
  })());
});
