const CACHE_NAME = 'ticketrs-scanner-v1';
const STATIC_ASSET_PREFIXES = ['/build/assets/', '/brand/'];
const STATIC_ASSET_PATHS = new Set(['/favicon.svg', '/manifest.webmanifest']);
const EXCLUDED_PREFIXES = ['/api/', '/dashboard', '/orders', '/login', '/register', '/logout'];
const SCANNER_ROUTE_PATTERN = /^\/events\/[^/]+\/scanner\/?$/;

self.addEventListener('install', (event) => {
    event.waitUntil(self.skipWaiting());
});

self.addEventListener('activate', (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) =>
                Promise.all(
                    keys
                        .filter((key) => key.startsWith('ticketrs-scanner-') && key !== CACHE_NAME)
                        .map((key) => caches.delete(key)),
                ),
            )
            .then(() => self.clients.claim()),
    );
});

self.addEventListener('fetch', (event) => {
    const request = event.request;
    if (request.method !== 'GET') {
        return;
    }

    const url = new URL(request.url);
    if (url.origin !== self.location.origin) {
        return;
    }

    if (EXCLUDED_PREFIXES.some((prefix) => url.pathname === prefix || url.pathname.startsWith(prefix))) {
        return;
    }

    const isStaticAsset =
        STATIC_ASSET_PATHS.has(url.pathname) || STATIC_ASSET_PREFIXES.some((prefix) => url.pathname.startsWith(prefix));

    if (isStaticAsset) {
        event.respondWith(cacheFirst(request));
        return;
    }

    if (request.mode === 'navigate' && SCANNER_ROUTE_PATTERN.test(url.pathname)) {
        event.respondWith(networkFirstNavigation(request));
    }
});

async function cacheFirst(request) {
    const cache = await caches.open(CACHE_NAME);
    const cached = await cache.match(request);
    if (cached) {
        return cached;
    }

    const response = await fetch(request);
    if (response.ok) {
        await cache.put(request, response.clone());
    }
    return response;
}

async function networkFirstNavigation(request) {
    const cache = await caches.open(CACHE_NAME);
    try {
        const response = await fetch(request);
        if (response.ok && response.headers.get('content-type')?.includes('text/html')) {
            await cache.put(request, response.clone());
        }
        return response;
    } catch {
        const cached = await cache.match(request);
        if (cached) {
            return cached;
        }
        const url = new URL(request.url);
        const fallback = await cache.match(url.pathname);
        if (fallback) {
            return fallback;
        }
        throw new Error('Scanner page is unavailable offline.');
    }
}
