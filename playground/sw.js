const prefix = "inkcommons-generators-" + self.registration.scope + "#";
const key = prefix + "VERSION";
const urls = ASSETS.map((file) => new URL(file, self.registration.scope).href);
self.addEventListener("install", (event) =>
  event.waitUntil(caches.open(key).then((cache) => cache.addAll(urls))),
);
self.addEventListener("activate", (event) =>
  event.waitUntil(
    (async () => {
      for (const old of await caches.keys())
        if (old.startsWith(prefix) && old !== key) await caches.delete(old);
      await self.clients.claim();
    })(),
  ),
);
self.addEventListener("fetch", (event) => {
  const u = new URL(event.request.url);
  u.search = "";
  if (event.request.method === "GET" && urls.includes(u.href))
    event.respondWith(
      caches
        .open(key)
        .then(
          async (cache) => (await cache.match(u.href)) || fetch(event.request),
        ),
    );
});
