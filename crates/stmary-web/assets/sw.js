/* sw.js — hand-authored runtime-caching service worker (plan §3.3).
 *
 * No vite-plugin-pwa exists in the trunk world, so this is the hand-written
 * equivalent of the live Workbox configuration:
 *   - importScripts the OneSignal Web SDK worker (ONE service worker serves
 *     both offline caching and push — never a competing second worker).
 *   - stale-while-revalidate for same-origin assets (trunk's hashed outputs
 *     are unknowable at authoring time, so there is NO hashed precache).
 *   - cache-first for Google Fonts (fonts.googleapis.com css + fonts.gstatic.com
 *     woff2, tolerant of opaque responses).
 *   - network-first for navigations with offline.html fallback.
 *   - `/api` requests are always network-only (navigateFallbackDenylist parity).
 *   - single-file size cap 5MB (live maximumFileSizeToCacheInBytes parity).
 *
 * Registration is prompt-style (no skipWaiting / no clients.claim on boot);
 * SKIP_WAITING is only honored as an explicit user message.
 */
/* global importScripts, addEventListener, skipWaiting, clients, caches, fetch */
importScripts('https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js');

const VERSION = 'v1';
const OFFLINE_CACHE = 'stmary-offline-' + VERSION;
const NAV_CACHE = 'stmary-nav-' + VERSION;
const ASSET_CACHE = 'stmary-assets-' + VERSION;
const FONT_CACHE = 'stmary-fonts-' + VERSION;
const OFFLINE_URL = 'offline.html';
const MAX_CACHE_ENTRIES = 60;
const MAX_ASSET_BYTES = 5000000; // 5MB — live Workbox parity
const FONT_HOSTS = ['fonts.googleapis.com', 'fonts.gstatic.com'];
const KEPT_CACHES = [OFFLINE_CACHE, NAV_CACHE, ASSET_CACHE, FONT_CACHE];

// ---------- install: precache ONLY the offline fallback page ----------
addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(OFFLINE_CACHE)
      .then((cache) => cache.add(new Request(OFFLINE_URL, { cache: 'reload' })))
      .catch(() => {})
  );
});

// ---------- activate: drop stale versions (no clients.claim) ----------
addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((names) =>
        Promise.all(names.filter((n) => !KEPT_CACHES.includes(n)).map((n) => caches.delete(n)))
      )
      .catch(() => {})
  );
});

// ---------- prompt-style activation: only on an explicit user message ----------
addEventListener('message', (event) => {
  if (event.data && event.data.type === 'SKIP_WAITING') {
    skipWaiting();
  }
});

function sameOrigin(url) {
  return url.origin === self.location.origin;
}

function isFontRequest(url) {
  return FONT_HOSTS.indexOf(url.hostname) !== -1;
}

function isApiRequest(url) {
  // navigateFallbackDenylist /^\/api/ parity — never cached, never faked.
  return sameOrigin(url) && url.pathname.indexOf('/api') === 0;
}

/** Trims a cache to MAX_CACHE_ENTRIES (oldest inserted first). */
function trim(cache) {
  return cache.keys().then((keys) => {
    if (keys.length <= MAX_CACHE_ENTRIES) return;
    return Promise.all(keys.slice(0, keys.length - MAX_CACHE_ENTRIES).map((k) => cache.delete(k)));
  });
}

/** Network-first for navigations; falls back to offline.html. */
async function handleNavigation(request) {
  const cache = await caches.open(NAV_CACHE);
  try {
    const response = await fetch(request);
    if (response && (response.ok || response.type === 'opaque')) {
      await cache.put(request, response.clone()).catch(() => {});
      await trim(cache).catch(() => {});
    }
    return response;
  } catch (error) {
    const cached = (await cache.match(request)) || (await caches.match(OFFLINE_URL));
    if (cached) return cached;
    throw error;
  }
}

/** Cache-first for fonts (opaque responses are cached as-is). */
async function handleFont(request) {
  const cache = await caches.open(FONT_CACHE);
  const cached = await cache.match(request);
  if (cached) return cached;
  const response = await fetch(request);
  if (response && (response.ok || response.type === 'opaque')) {
    await cache.put(request, response.clone()).catch(() => {});
  }
  return response;
}

/** Stale-while-revalidate for same-origin assets (hashed trunk outputs). */
async function handleAsset(request) {
  const cache = await caches.open(ASSET_CACHE);
  const cached = await cache.match(request);
  const network = fetch(request)
    .then((response) => {
      if (response && response.ok && sameOrigin(request.url)) {
        const size = parseInt(response.headers.get('content-length') || '0', 10);
        if (size <= MAX_ASSET_BYTES) {
          cache.put(request, response.clone()).catch(() => {});
          trim(cache).catch(() => {});
        }
      }
      return response;
    })
    .catch(() => null);
  if (cached) {
    network.catch(() => {}); // background revalidation stays silent
    return cached;
  }
  const fresh = await network;
  if (fresh) return fresh;
  throw new Error('offline-and-uncached');
}

addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET') return; // pushes/auth POSTs stay online
  const url = new URL(request.url);
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return;
  if (isApiRequest(url)) return; // network-only passthrough
  if (request.mode === 'navigate') {
    event.respondWith(handleNavigation(request));
    return;
  }
  if (isFontRequest(url)) {
    event.respondWith(handleFont(request));
    return;
  }
  if (sameOrigin(url)) {
    event.respondWith(handleAsset(request));
  }
  // Everything else (cross-origin CDNs, analytics...) is left to the network.
});
